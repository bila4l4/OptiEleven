//! The tasks that programs leave to run by themselves.

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::TaskScheduler::{
    IExecAction, ITaskFolder, ITaskService, TASK_ACTION_EXEC, TASK_CREATE_OR_UPDATE,
    TASK_ENUM_HIDDEN, TASK_LOGON_INTERACTIVE_TOKEN, TASK_LOGON_NONE, TaskScheduler,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, Interface, Result};

fn service() -> Result<ITaskService> {
    let none = VARIANT::default();
    // SAFETY: plain COM calls. A thread that already started COM in another way is fine too.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        service.Connect(&none, &none, &none, &none)?;
        Ok(service)
    }
}

fn text(from: &BSTR) -> String {
    String::from_utf16_lossy(from)
}

/// The folder and the name.
fn parts(path: &str) -> (&str, &str) {
    match path.rsplit_once('\\') {
        Some(("", name)) => ("\\", name),
        Some((folder, name)) => (folder, name),
        None => ("\\", path),
    }
}

pub fn with_programs() -> Result<Vec<(String, String)>> {
    let mut found = Vec::new();
    // SAFETY: COM calls on live interfaces.
    unsafe {
        let mut left = vec![service()?.GetFolder(&BSTR::from("\\"))?];
        while let Some(folder) = left.pop() {
            // one that does not let read it does not stop the rest
            let _ = of_folder(&folder, &mut found);
            let Ok(folders) = folder.GetFolders(0) else { continue };
            for number in 1..=folders.Count().unwrap_or(0) {
                let Ok(inside) = folders.get_Item(&VARIANT::from(number)) else { continue };
                if inside.Path().is_ok_and(|path| !text(&path).starts_with(r"\Microsoft")) {
                    left.push(inside);
                }
            }
        }
    }
    Ok(found)
}

unsafe fn of_folder(folder: &ITaskFolder, found: &mut Vec<(String, String)>) -> Result<()> {
    // SAFETY: COM calls on live interfaces.
    unsafe {
        let tasks = folder.GetTasks(TASK_ENUM_HIDDEN.0)?;
        for number in 1..=tasks.Count()? {
            let task = tasks.get_Item(&VARIANT::from(number))?;
            let Ok(actions) = task.Definition().and_then(|definition| definition.Actions()) else {
                continue;
            };
            let mut count = 0;
            actions.Count(&mut count)?;
            for number in 1..=count {
                let action = actions.get_Item(number)?;
                let mut kind = Default::default();
                action.Type(&mut kind)?;
                if kind != TASK_ACTION_EXEC {
                    continue;
                }
                let mut program = BSTR::new();
                action.cast::<IExecAction>()?.Path(&mut program)?;
                found.push((text(&task.Path()?), text(&program)));
            }
        }
    }
    Ok(())
}

pub fn delete(path: &str) -> Result<()> {
    let (folder, name) = parts(path);
    // SAFETY: COM calls on live interfaces.
    unsafe { service()?.GetFolder(&BSTR::from(folder))?.DeleteTask(&BSTR::from(name), 0) }
}

/// The same, with who can change it and who can start it, for the task and for its folder.
pub fn register_guarded(path: &str, xml: &str, rights: &str, folder_rights: &str) -> Result<()> {
    let (folder, name) = parts(path);
    let (none, text) = (VARIANT::default(), |text: &str| VARIANT::from(BSTR::from(text)));
    // SAFETY: COM calls on live interfaces.
    unsafe {
        let service = service()?;
        let place = service.GetFolder(&BSTR::from(folder)).or_else(|_| {
            let root = service.GetFolder(&BSTR::from("\\"))?;
            root.CreateFolder(&BSTR::from(folder), &text(folder_rights))
        })?;
        place.RegisterTask(
            &BSTR::from(name),
            &BSTR::from(xml),
            TASK_CREATE_OR_UPDATE.0,
            &none,
            &none,
            TASK_LOGON_INTERACTIVE_TOKEN,
            &text(rights),
        )?;
    }
    Ok(())
}

/// Starts it now. `argument` takes the place of `$(Arg0)`.
pub fn run(path: &str, argument: &str) -> Result<()> {
    let (folder, name) = parts(path);
    // SAFETY: COM calls on live interfaces.
    unsafe {
        let task = service()?.GetFolder(&BSTR::from(folder))?.GetTask(&BSTR::from(name))?;
        task.Run(&VARIANT::from(BSTR::from(argument)))?;
    }
    Ok(())
}

/// In the folder where it was. If the folder went with its last task, it is made again.
pub fn register(path: &str, xml: &str) -> Result<()> {
    let (folder, name) = parts(path);
    let none = VARIANT::default();
    // SAFETY: COM calls on live interfaces.
    unsafe {
        let service = service()?;
        let place = service.GetFolder(&BSTR::from(folder)).or_else(|_| {
            service.GetFolder(&BSTR::from("\\"))?.CreateFolder(&BSTR::from(folder), &none)
        })?;
        place.RegisterTask(
            &BSTR::from(name),
            &BSTR::from(xml),
            TASK_CREATE_OR_UPDATE.0,
            &none,
            &none,
            TASK_LOGON_NONE,
            &none,
        )?;
    }
    Ok(())
}
