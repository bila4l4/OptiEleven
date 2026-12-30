//! The real Windows.

mod apps;
mod clean;
mod defender;
mod power;
mod restore;
pub(crate) mod tasks;

use std::cell::OnceCell;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;

use serde_json::Value;
use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_PATH_NOT_FOUND, VARIANT_BOOL, WIN32_ERROR,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE,
    REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegEnumKeyExW,
    RegEnumValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::Win32::System::Services::{
    ChangeServiceConfig2W, ChangeServiceConfigW, CloseServiceHandle, ControlService, DeleteService,
    ENUM_SERVICE_STATUSW, ENUM_SERVICE_TYPE, EnumDependentServicesW, OpenSCManagerW, OpenServiceW,
    QueryServiceStatus, SC_HANDLE, SC_MANAGER_CONNECT, SERVICE_ACTIVE, SERVICE_CHANGE_CONFIG,
    SERVICE_CONFIG_DELAYED_AUTO_START_INFO, SERVICE_CONTROL_STOP, SERVICE_DELAYED_AUTO_START_INFO,
    SERVICE_ENUMERATE_DEPENDENTS, SERVICE_ERROR, SERVICE_NO_CHANGE, SERVICE_QUERY_STATUS,
    SERVICE_RUNNING, SERVICE_START, SERVICE_START_TYPE, SERVICE_STATUS, SERVICE_STOP,
    SERVICE_STOPPED, StartServiceW,
};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::System::TaskScheduler::{IRegisteredTask, ITaskService, TaskScheduler};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, HSTRING, PCWSTR, PWSTR};

pub use apps::onedrive_block;

use crate::check::rules::DefenderJob;
use crate::clean::Junk;
use crate::fps::Drawn;
use crate::fps::live::{self, Rate};
use crate::fps::record::{self, PLAN, Stage};
use crate::network::Adapter;
use crate::repair::{Ending, Going, Repair};
use crate::system::{
    Error, Kind, Level, RegState, Result, ServiceState, System, TaskState, decode, encode, why,
};

/// Who writes down what happens: the log, the window.
pub type Log = Box<dyn FnMut(Level, &str)>;

pub struct RealSystem {
    log: Log,
    tasks: OnceCell<ITaskService>,
    /// The SID of who uses the PC, if this runs with another account. Empty: this account.
    pub person: String,
}

impl RealSystem {
    pub fn new(log: Log) -> Self {
        Self { log, tasks: OnceCell::new(), person: String::new() }
    }

    fn find_task(&self, path: &str) -> Result<Option<IRegisteredTask>> {
        let fail = |e| windows_error(&format!("No se pudo leer la tarea {path}"), &e);
        if self.tasks.get().is_none() {
            // SAFETY: plain COM calls. A thread that already started COM in another way is fine too.
            let service = unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let service: ITaskService =
                    CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER).map_err(fail)?;
                let none = VARIANT::default();
                service.Connect(&none, &none, &none, &none).map_err(fail)?;
                service
            };
            let _ = self.tasks.set(service);
        }
        let Some(service) = self.tasks.get() else { return Ok(None) };
        let (folder, name) = path.rsplit_once('\\').unwrap_or(("", path));
        let folder = if folder.is_empty() { "\\" } else { folder };
        // SAFETY: COM calls on a live interface.
        let found = unsafe {
            service.GetFolder(&BSTR::from(folder)).and_then(|f| f.GetTask(&BSTR::from(name)))
        };
        match found {
            Ok(task) => Ok(Some(task)),
            Err(e) if is_missing(&e) => Ok(None),
            Err(e) => Err(fail(e)),
        }
    }

    pub fn has_key(&self, path: &str) -> bool {
        Key::open(path, false).is_ok_and(|key| key.is_some())
    }

    /// The tasks that are not of Windows, each one with the program that it runs.
    pub fn tasks_with_programs(&self) -> Vec<(String, String)> {
        tasks::with_programs().unwrap_or_default()
    }

    /// `None`: it is not there.
    pub fn task_xml(&self, path: &str) -> Result<Option<String>> {
        let Some(task) = self.find_task(path)? else { return Ok(None) };
        // SAFETY: COM call on a live interface.
        unsafe { task.Xml() }
            .map(|text| Some(String::from_utf16_lossy(&text)))
            .map_err(|e| windows_error(&format!("No se pudo leer la tarea {path}"), &e))
    }

    pub fn delete_task(&mut self, path: &str) -> Result<()> {
        tasks::delete(path)
            .map_err(|e| windows_error(&format!("No se pudo borrar la tarea {path}"), &e))
    }

    pub fn register_task(&mut self, path: &str, xml: &str) -> Result<()> {
        tasks::register(path, xml)
            .map_err(|e| windows_error(&format!("No se pudo cambiar la tarea {path}"), &e))
    }

    /// Stopped before.
    pub fn delete_service(&mut self, name: &str) -> Result<()> {
        self.stop(name);
        let service = Service::open(name, DELETE_ACCESS);
        // SAFETY: the handle is open.
        service
            .and_then(|service| unsafe { DeleteService(service.0) })
            .map_err(|e| windows_error(&format!("No se pudo borrar el servicio {name}"), &e))
    }

    /// Stops it and what depends on it. Not stopping is not an error: the start type is already set.
    fn stop(&mut self, name: &str) {
        for service in dependents(name).into_iter().chain([name.to_string()]) {
            if let Err(e) = stop_one(&service) {
                self.log(
                    Level::Warn,
                    &format!("El servicio {service} parará al reiniciar: {}", why(&e)),
                );
            }
        }
    }
}

impl System for RealSystem {
    fn reg(&self, path: &str, name: &str) -> Result<RegState> {
        let missing = RegState {
            path: path.into(),
            name: name.into(),
            exists: false,
            value: Value::Null,
            kind: None,
        };
        let Some(key) = Key::open(path, false)? else { return Ok(missing) };
        let Some((kind, bytes)) = key.read(name).map_err(|e| reg_error("leer", path, name, e))?
        else {
            return Ok(missing);
        };
        let kind = kind_of(kind)
            .ok_or_else(|| Error::new(format!("Tipo de valor desconocido en {path}\\{name}")))?;
        Ok(RegState { exists: true, value: decode(&bytes, kind), kind: Some(kind), ..missing })
    }

    fn set_reg(&mut self, path: &str, name: &str, value: &Value, kind: Kind) -> Result<()> {
        let bytes = encode(value, kind)?;
        let key = Key::create(path)?;
        // SAFETY: the key is open and the slice lives through the call.
        unsafe { RegSetValueExW(key.0, &HSTRING::from(name), None, type_of(kind), Some(&bytes)) }
            .ok()
            .map_err(|e| windows_error(&format!("No se pudo cambiar {path}\\{name}"), &e))
    }

    fn delete_reg(&mut self, path: &str, name: &str) -> Result<()> {
        let Some(key) = Key::open(path, true)? else { return Ok(()) };
        // SAFETY: the key is open.
        match unsafe { RegDeleteValueW(key.0, &HSTRING::from(name)) } {
            ERROR_FILE_NOT_FOUND => Ok(()),
            result => result
                .ok()
                .map_err(|e| windows_error(&format!("No se pudo borrar {path}\\{name}"), &e)),
        }
    }

    fn service(&self, name: &str) -> Result<Option<ServiceState>> {
        let path = service_key(name);
        if Key::open(&path, false)?.is_none() {
            return Ok(None);
        }
        // as 2.9 reads it: a missing Start is 0, and only 1 is delayed
        let start = self.reg(&path, "Start")?.value.as_i64().unwrap_or(0);
        let delayed = self.reg(&path, "DelayedAutostart")?.value == 1;
        Ok(Some(ServiceState {
            name: name.into(),
            start: i32::try_from(start).unwrap_or(0),
            delayed,
        }))
    }

    fn set_service(&mut self, name: &str, start: i32, delayed: bool) -> Result<()> {
        if self.service(name)?.is_none() {
            return Ok(());
        }
        if !(2..=4).contains(&start) {
            return Err(Error::new(format!("Tipo de inicio no válido para {name}: {start}")));
        }
        if let Err(e) = configure(name, start, delayed) {
            // some services do not let anyone change them that way: through the registry
            self.set_reg(&service_key(name), "Start", &start.into(), Kind::DWord).map_err(
                |_| windows_error(&format!("No se pudo cambiar el servicio {name}"), &e),
            )?;
        }
        match start {
            4 => self.stop(name),
            // Only undo sets it to automatic: started now, as it was before, not at the next restart
            2 => {
                if let Err(e) = Service::open(name, SERVICE_START).and_then(|s| s.start()) {
                    self.log(
                        Level::Warn,
                        &format!("El servicio {name} arrancará al reiniciar: {}", why(&e)),
                    );
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn task(&self, path: &str) -> Result<Option<TaskState>> {
        let Some(task) = self.find_task(path)? else { return Ok(None) };
        // SAFETY: COM call on a live interface.
        let enabled = unsafe { task.Enabled() }
            .map_err(|e| windows_error(&format!("No se pudo leer la tarea {path}"), &e))?;
        Ok(Some(TaskState { task: path.into(), enabled: enabled.as_bool() }))
    }

    fn set_task(&mut self, path: &str, enabled: bool) -> Result<()> {
        let Some(task) = self.find_task(path)? else { return Ok(()) };
        // SAFETY: COM call on a live interface.
        unsafe { task.SetEnabled(VARIANT_BOOL::from(enabled)) }
            .map_err(|e| windows_error(&format!("No se pudo cambiar la tarea {path}"), &e))
    }

    fn log(&mut self, level: Level, text: &str) {
        (self.log)(level, text);
    }

    fn delete_key(&mut self, path: &str) -> Result<()> {
        let (root, sub) = split(path)?;
        // SAFETY: plain call with a name that lives through it.
        match unsafe { RegDeleteTreeW(root, &HSTRING::from(sub)) } {
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(()),
            result => {
                result.ok().map_err(|e| windows_error(&format!("No se pudo borrar {path}"), &e))
            }
        }
    }

    fn power_plan(&self) -> Result<String> {
        power::active_plan()
    }

    fn has_power_plan(&self, plan: &str) -> bool {
        power::has_plan(plan)
    }

    fn set_power_plan(&mut self, plan: &str) -> Result<()> {
        power::set_active_plan(plan)
    }

    fn delete_power_plan(&mut self, plan: &str) -> Result<()> {
        power::delete_plan(plan)
    }

    fn power_setting(&self, plan: &str, group: &str, setting: &str) -> Result<Option<u32>> {
        power::setting(plan, group, setting)
    }

    fn set_power_setting(
        &mut self,
        plan: &str,
        group: &str,
        setting: &str,
        value: u32,
    ) -> Result<()> {
        power::set_setting(plan, group, setting, value)
    }

    fn power_mode(&self) -> Result<String> {
        power::mode()
    }

    fn set_power_mode(&mut self, mode: &str) -> Result<()> {
        power::set_mode(mode)
    }

    fn set_hibernation(&mut self, on: bool) -> Result<()> {
        power::set_hibernation(on)
    }

    fn set_memory_compression(&mut self, on: bool) -> Result<()> {
        power::set_memory_compression(on)
    }

    fn apps(&self) -> Result<Vec<String>> {
        apps::installed(&self.person)
    }

    fn remove_apps(&mut self, names: &[&str]) -> Result<Vec<Error>> {
        apps::remove(self, names)
    }

    fn has_onedrive(&self) -> bool {
        apps::has_onedrive()
    }

    fn onedrive_block(&self) -> Option<String> {
        apps::why_onedrive_stays(self)
    }

    fn remove_onedrive(&mut self) -> Result<()> {
        apps::remove_onedrive()
    }

    /// Windows makes only one in 24 hours, whoever asks for it. That limit is lifted for this one, and always comes back.
    fn restore_point(&mut self) -> Result<()> {
        const LIMIT: (&str, &str) = (
            r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore",
            "SystemRestorePointCreationFrequency",
        );
        let drive = system_folder()?
            .components()
            .next()
            .map_or_else(String::new, |drive| format!(r"{}\", drive.as_os_str().to_string_lossy()));
        // if it cannot be turned on, making the point says why
        let _ = restore::turn_on(&drive);
        let before = self.reg(LIMIT.0, LIMIT.1)?;
        self.set_reg(LIMIT.0, LIMIT.1, &0.into(), Kind::DWord)?;
        let made = restore::make("OptiEleven");
        let back = match before.kind {
            Some(kind) => self.set_reg(LIMIT.0, LIMIT.1, &before.value, kind),
            None => self.delete_reg(LIMIT.0, LIMIT.1),
        };
        if let Err(e) = back {
            let text = format!("No se pudo restaurar {}: {}", LIMIT.1, e.message);
            self.log(Level::Warn, &text);
        }
        made
    }

    fn defender(&mut self, job: DefenderJob) -> Result<()> {
        defender::run(job)
    }

    fn clean(&mut self, junk: Junk, gone: &mut dyn FnMut(u64)) -> Result<u64> {
        clean::run(junk, gone)
    }

    fn repair(&mut self, repair: Repair, going: &mut dyn FnMut(Going)) -> Result<Ending> {
        crate::repair::run::run(repair, going)
    }

    fn adapters(&self) -> Vec<Adapter> {
        crate::network::adapters()
    }

    fn set_dns(&mut self, guid: &str, servers: &[std::net::IpAddr]) -> Result<()> {
        crate::network::dns::set(guid, servers)
    }

    fn is_running(&self, name: &str) -> bool {
        is_service_running(name)
    }

    fn needing(&self, name: &str) -> Vec<String> {
        dependents(name)
    }

    fn run_service(&mut self, name: &str, on: bool) -> Result<()> {
        let done = if on { start_service(name) } else { stop_service(name) };
        done.map_err(|e| Error { message: why(&e), code: Some(e.code().0) })
    }

    fn measure(
        &mut self,
        stop: &AtomicBool,
        left: &mut dyn FnMut(Stage, u32),
    ) -> Result<Vec<Drawn>> {
        let me = std::env::current_exe().map_err(|e| Error::new(e.to_string()))?;
        // where nobody else writes
        let csv = crate::folders::Folders::of_this_pc()?.secure.join("fps.csv");
        record::record(&me.with_file_name(record::PROGRAM), &csv, PLAN, stop, left)
    }

    fn live(&mut self, stop: &AtomicBool, say: &mut dyn FnMut(Vec<Rate>)) -> Result<()> {
        let me = std::env::current_exe().map_err(|e| Error::new(e.to_string()))?;
        live::live(&me.with_file_name(record::PROGRAM), stop, say)
    }
}

/// `C:\Windows\System32`, asked to Windows: the variables of the environment can be changed by the person.
pub fn system_folder() -> Result<PathBuf> {
    let mut buffer = [0_u16; 260];
    // SAFETY: the buffer lives through the call.
    let length = unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize;
    match buffer.get(..length) {
        Some(path) if length > 0 => Ok(PathBuf::from(String::from_utf16_lossy(path))),
        _ => Err(Error::new("No se encuentra la carpeta de Windows")),
    }
}

/// Runs a program of Windows, without a window, and waits for it, but not for what it leaves running: that is why its
/// output is not read.
pub(crate) fn run_program(program: &Path, args: &[&str]) -> Result<()> {
    const NO_WINDOW: u32 = 0x0800_0000;
    let name = program.file_name().unwrap_or_default().to_string_lossy();
    let status = Command::new(program)
        .args(args)
        .env("PSModulePath", program.with_file_name("Modules"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .status()
        .map_err(|e| windows_error(&format!("No se pudo abrir {name}"), &e.into()))?;
    if status.success() {
        return Ok(());
    }
    let code = status.code();
    let number = code.map_or("?".into(), |code| code.to_string());
    Err(Error { message: format!("{name} devolvió {number}"), code })
}

fn windows_error(what: &str, e: &windows::core::Error) -> Error {
    let code = WIN32_ERROR::from_error(e).map_or(e.code().0, |w| w.0.cast_signed());
    Error { message: format!("{what}: {}", why(e)), code: Some(code) }
}

fn reg_error(verb: &str, path: &str, name: &str, e: WIN32_ERROR) -> Error {
    windows_error(&format!("No se pudo {verb} {path}\\{name}"), &e.into())
}

fn is_missing(e: &windows::core::Error) -> bool {
    [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND].iter().any(|m| e.code() == m.to_hresult())
}

// ---------- registry

/// The names of the keys right below. None is also what comes out when the key is not there or cannot be read.
pub fn subkeys(path: &str) -> Vec<String> {
    Key::open(path, false).ok().flatten().map_or_else(Vec::new, |key| key.names())
}

/// The names of the values of a key, in the same way.
pub(crate) fn values(path: &str) -> Vec<String> {
    Key::open(path, false).ok().flatten().map_or_else(Vec::new, |key| key.values())
}

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: opened by this type and closed only here.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

impl Key {
    /// None: the key does not exist.
    fn open(path: &str, write: bool) -> Result<Option<Self>> {
        let (root, sub) = split(path)?;
        let access = if write { KEY_SET_VALUE } else { KEY_READ };
        let mut key = HKEY::default();
        // SAFETY: `key` lives through the call.
        match unsafe { RegOpenKeyExW(root, &HSTRING::from(sub), None, access, &mut key) } {
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
            result => match result.ok() {
                Ok(()) => Ok(Some(Self(key))),
                Err(e) => Err(windows_error(&format!("No se pudo abrir {path}"), &e)),
            },
        }
    }

    fn create(path: &str) -> Result<Self> {
        let (root, sub) = split(path)?;
        let mut key = HKEY::default();
        // SAFETY: `key` lives through the call.
        unsafe {
            RegCreateKeyExW(
                root,
                &HSTRING::from(sub),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut key,
                None,
            )
        }
        .ok()
        .map_err(|e| windows_error(&format!("No se pudo crear {path}"), &e))?;
        Ok(Self(key))
    }

    /// The keys right below.
    fn names(&self) -> Vec<String> {
        let one = |index| {
            let mut name = [0_u16; 256]; // the longest that Windows allows, and its end
            let mut length = 256;
            let place = Some(PWSTR(name.as_mut_ptr()));
            // SAFETY: `length` is the size of `name`, and both live through the call.
            let result =
                unsafe { RegEnumKeyExW(self.0, index, place, &mut length, None, None, None, None) };
            result.is_ok().then(|| String::from_utf16_lossy(&name[..length as usize]))
        };
        (0..).map_while(one).collect()
    }

    fn values(&self) -> Vec<String> {
        let one = |index| {
            let mut name = vec![0_u16; 16_384]; // the longest that Windows allows, and its end
            let mut length = 16_384;
            let place = Some(PWSTR(name.as_mut_ptr()));
            // SAFETY: `length` is the size of `name`, and both live through the call.
            let result =
                unsafe { RegEnumValueW(self.0, index, place, &mut length, None, None, None, None) };
            result.is_ok().then(|| String::from_utf16_lossy(&name[..length as usize]))
        };
        (0..).map_while(one).collect()
    }

    fn read(
        &self,
        name: &str,
    ) -> std::result::Result<Option<(REG_VALUE_TYPE, Vec<u8>)>, WIN32_ERROR> {
        let name = HSTRING::from(name);
        let mut bytes = vec![0_u8; 512];
        loop {
            let mut kind = REG_VALUE_TYPE::default();
            let mut size = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
            // SAFETY: `size` is the length of `bytes`, and all of it lives through the call.
            let result = unsafe {
                RegQueryValueExW(
                    self.0,
                    &name,
                    None,
                    Some(&mut kind),
                    Some(bytes.as_mut_ptr()),
                    Some(&mut size),
                )
            };
            match result {
                WIN32_ERROR(0) => {
                    bytes.truncate(size as usize);
                    return Ok(Some((kind, bytes)));
                }
                ERROR_FILE_NOT_FOUND => return Ok(None),
                // it can grow between two reads
                ERROR_MORE_DATA => bytes.resize((size as usize).max(bytes.len() * 2), 0),
                error => return Err(error),
            }
        }
    }
}

fn split(path: &str) -> Result<(HKEY, &str)> {
    let (root, sub) = path.split_once(":\\").unwrap_or((path, ""));
    let root = match root.to_ascii_uppercase().as_str() {
        "HKLM" => HKEY_LOCAL_MACHINE,
        "HKCU" => HKEY_CURRENT_USER,
        _ => return Err(Error::new(format!("Ruta de registro no válida: {path}"))),
    };
    if sub.is_empty() {
        Err(Error::new(format!("Ruta de registro no válida: {path}")))
    } else {
        Ok((root, sub))
    }
}

const KINDS: [(Kind, u32); 7] = [
    (Kind::None, 0),
    (Kind::String, 1),
    (Kind::ExpandString, 2),
    (Kind::Binary, 3),
    (Kind::DWord, 4),
    (Kind::MultiString, 7),
    (Kind::QWord, 11),
];

fn kind_of(number: REG_VALUE_TYPE) -> Option<Kind> {
    KINDS.iter().find(|(_, n)| *n == number.0).map(|(kind, _)| *kind)
}

fn type_of(kind: Kind) -> REG_VALUE_TYPE {
    REG_VALUE_TYPE(KINDS.iter().find(|(k, _)| *k == kind).map_or(0, |(_, n)| *n))
}

// ---------- services

struct Service(SC_HANDLE);

/// To delete it.
const DELETE_ACCESS: u32 = 0x0001_0000;

impl Drop for Service {
    fn drop(&mut self) {
        // SAFETY: opened by this type and closed only here.
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

impl Service {
    fn open(name: &str, access: u32) -> windows::core::Result<Self> {
        // SAFETY: plain calls; both handles are closed by `Drop`.
        unsafe {
            let manager = Self(OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT)?);
            Ok(Self(OpenServiceW(manager.0, &HSTRING::from(name), access)?))
        }
    }

    fn start(&self) -> windows::core::Result<()> {
        const ALREADY_RUNNING: WIN32_ERROR = WIN32_ERROR(1056);
        // SAFETY: the handle is open.
        match unsafe { StartServiceW(self.0, None) } {
            Err(e) if e.code() == ALREADY_RUNNING.to_hresult() => Ok(()),
            result => result,
        }
    }
}

pub(crate) fn is_service_running(name: &str) -> bool {
    let mut status = SERVICE_STATUS::default();
    // SAFETY: the handle is open and `status` lives through the call.
    Service::open(name, SERVICE_QUERY_STATUS)
        .and_then(|service| unsafe { QueryServiceStatus(service.0, &mut status) })
        .is_ok_and(|()| status.dwCurrentState == SERVICE_RUNNING)
}

pub fn service_key(name: &str) -> String {
    format!(r"HKLM:\SYSTEM\CurrentControlSet\Services\{name}")
}

fn configure(name: &str, start: i32, delayed: bool) -> windows::core::Result<()> {
    let service = Service::open(name, SERVICE_CHANGE_CONFIG)?;
    let null = PCWSTR::null();
    // SAFETY: the handle is open, and null or "no change" leaves the rest as it is.
    unsafe {
        ChangeServiceConfigW(
            service.0,
            ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
            SERVICE_START_TYPE(start.cast_unsigned()),
            SERVICE_ERROR(SERVICE_NO_CHANGE),
            null,
            null,
            None,
            null,
            null,
            null,
            null,
        )?;
        if start == 2 {
            let info = SERVICE_DELAYED_AUTO_START_INFO { fDelayedAutostart: delayed.into() };
            ChangeServiceConfig2W(
                service.0,
                SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
                Some((&raw const info).cast()),
            )?;
        }
    }
    Ok(())
}

fn stop_one(name: &str) -> windows::core::Result<()> {
    const NOT_RUNNING: WIN32_ERROR = WIN32_ERROR(1062);
    let service = Service::open(name, SERVICE_STOP | SERVICE_QUERY_STATUS)?;
    let mut status = SERVICE_STATUS::default();
    // SAFETY: the handle is open and `status` lives through the calls.
    unsafe {
        match ControlService(service.0, SERVICE_CONTROL_STOP, &mut status) {
            Err(e) if e.code() == NOT_RUNNING.to_hresult() => return Ok(()),
            result => result?,
        }
        // up to 10 seconds: what depends on it has to be down before the next one stops
        for _ in 0..100 {
            QueryServiceStatus(service.0, &mut status)?;
            if status.dwCurrentState == SERVICE_STOPPED {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    Ok(())
}

/// It and what depends on it.
pub(crate) fn stop_service(name: &str) -> windows::core::Result<()> {
    for service in dependents(name) {
        let _ = stop_one(&service);
    }
    stop_one(name)
}

pub(crate) fn start_service(name: &str) -> windows::core::Result<()> {
    Service::open(name, SERVICE_START)?.start()
}

/// The running services that need this one, in the order to stop them.
fn dependents(name: &str) -> Vec<String> {
    let Ok(service) = Service::open(name, SERVICE_ENUMERATE_DEPENDENTS) else { return Vec::new() };
    let (mut needed, mut count) = (0, 0);
    // SAFETY: the first call only asks for the size. The second one gets a buffer of that size, aligned for the
    // structure, and Windows writes `count` of them at its start, with their texts inside the same buffer.
    unsafe {
        let _ = EnumDependentServicesW(service.0, SERVICE_ACTIVE, None, 0, &mut needed, &mut count);
        if needed == 0 {
            return Vec::new();
        }
        let size = size_of::<ENUM_SERVICE_STATUSW>();
        let mut list = vec![ENUM_SERVICE_STATUSW::default(); (needed as usize).div_ceil(size)];
        let first = list.as_mut_ptr();
        if EnumDependentServicesW(
            service.0,
            SERVICE_ACTIVE,
            Some(first),
            needed,
            &mut needed,
            &mut count,
        )
        .is_err()
        {
            return Vec::new();
        }
        list.iter().take(count as usize).filter_map(|s| s.lpServiceName.to_string().ok()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn does_not_wait_for_what_the_program_leaves_running() {
        let cmd = system_folder().unwrap().join("cmd.exe");
        let start = std::time::Instant::now();
        run_program(&cmd, &["/c", "start /b ping -n 5 127.0.0.1"]).unwrap();
        assert!(start.elapsed().as_secs() < 3);
        assert_eq!(run_program(&cmd, &["/c", "exit 7"]).unwrap_err().code, Some(7));
    }
}
