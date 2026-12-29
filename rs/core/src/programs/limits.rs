//! What can never be taken away, whoever asks for it and whatever program it seems to belong to.

use std::path::{Path, PathBuf};

use regex_lite::Regex;
use windows::Win32::UI::Shell::*;
use windows::core::GUID;

use super::left::{Kind, Left};
use crate::clean::Side;
use crate::folders::known;
use crate::real::service_key;

/// In lower case, and without the last bar.
fn low(path: &Path) -> String {
    path.to_string_lossy().to_lowercase().trim_end_matches('\\').to_string()
}

/// It is that folder, or something of it.
pub fn is_inside(path: &Path, folder: &Path) -> bool {
    let (path, folder) = (low(path), low(folder));
    !folder.is_empty() && (path == folder || path.starts_with(&format!("{folder}\\")))
}

/// In a folder that only Windows and administrators can write.
pub fn is_safe(file: &Path) -> bool {
    [&FOLDERID_Windows, &FOLDERID_ProgramFiles, &FOLDERID_ProgramFilesX86]
        .into_iter()
        .filter_map(|id| known(id).ok())
        .any(|folder| is_inside(file, &folder))
        && super::moving::is_itself(file)
}

pub struct Limits {
    pub windows: PathBuf,
    /// The folder of the person.
    pub home: PathBuf,
    /// They stay, and so does what has one of them inside.
    pub stay: Vec<PathBuf>,
    /// All that they have stays too.
    pub whole: Vec<PathBuf>,
}

impl Limits {
    pub fn of_this_pc() -> Option<Self> {
        let folder = |id: &GUID| known(id).ok();
        let windows = folder(&FOLDERID_Windows)?;
        let home = folder(&FOLDERID_Profile)?;
        let local = folder(&FOLDERID_LocalAppData)?;
        let roaming = folder(&FOLDERID_RoamingAppData)?;
        let low = folder(&FOLDERID_LocalAppDataLow)?;
        let shared = folder(&FOLDERID_ProgramData)?;
        let drive = windows.parent()?.to_path_buf();
        let programs =
            [&FOLDERID_ProgramFiles, &FOLDERID_ProgramFilesX86, &FOLDERID_ProgramFilesX64];
        let mut programs: Vec<PathBuf> = programs.into_iter().filter_map(folder).collect();
        programs.push(drive.join("Program Files (Arm)"));

        let mut stay = vec![windows.clone(), home.clone(), local.clone(), roaming.clone()];
        stay.extend([low.clone(), shared.clone()]);
        stay.extend(home.parent().map(Path::to_path_buf));
        for id in [
            &FOLDERID_Public,
            &FOLDERID_Desktop,
            &FOLDERID_Documents,
            &FOLDERID_Downloads,
            &FOLDERID_Music,
            &FOLDERID_Pictures,
            &FOLDERID_Videos,
            &FOLDERID_SavedGames,
            &FOLDERID_StartMenu,
            &FOLDERID_Programs,
            &FOLDERID_Startup,
            &FOLDERID_CommonStartMenu,
            &FOLDERID_CommonPrograms,
            &FOLDERID_CommonStartup,
            &FOLDERID_PublicDesktop,
            &FOLDERID_PublicDocuments,
            &FOLDERID_OneDrive,
        ] {
            stay.extend(folder(id));
        }
        stay.extend(["Downloads", "Saved Games", "OneDrive"].map(|name| home.join(name)));
        let of_local = ["Programs", "Temp", "Packages", "Microsoft", "Google", "OptiEleven"];
        stay.extend(of_local.map(|name| local.join(name)));
        stay.extend([roaming.join("Microsoft"), low.join("Microsoft")]);
        let of_shared =
            ["Microsoft", "Package Cache", "Packages", "OptiEleven", "OptiEleven.secure"];
        stay.extend(of_shared.map(|name| shared.join(name)));
        for programs in programs {
            for name in [
                "Common Files",
                r"Common Files\Microsoft Shared",
                r"Common Files\System",
                r"Common Files\Services",
                "WindowsApps",
                "Windows Defender",
                "Microsoft",
                r"Microsoft\Edge",
                r"Microsoft\EdgeWebView",
                "Google",
                "dotnet",
                "Internet Explorer",
                "Windows NT",
                "WindowsPowerShell",
                "Reference Assemblies",
                "MSBuild",
                "ModifiableWindowsApps",
            ] {
                stay.push(programs.join(name));
            }
            stay.push(programs);
        }
        let whole = vec![
            windows.clone(),
            shared.join("Microsoft"),
            shared.join("OptiEleven"),
            shared.join("OptiEleven.secure"),
            local.join(r"Microsoft\Windows"),
            roaming.join(r"Microsoft\Windows"),
            local.join("Packages"),
            local.join("OptiEleven"),
            known(&FOLDERID_ProgramFiles).ok()?.join("WindowsApps"),
            drive.join("$Recycle.Bin"),
            drive.join("System Volume Information"),
            drive.join("Recovery"),
            drive.join("Boot"),
        ];
        Some(Self { windows, home, stay, whole })
    }

    /// Who takes it away.
    pub fn side(&self, left: &Left) -> Side {
        let of_person = match left.kind {
            Kind::Folder | Kind::File => is_inside(Path::new(&left.path), &self.home),
            Kind::Key | Kind::Value => left.path.starts_with("HKCU:"),
            Kind::Service | Kind::Task => false,
        };
        if of_person { Side::Person } else { Side::Windows }
    }

    /// `others`: where the other programs live.
    pub fn can_go(&self, left: &Left, others: &[PathBuf]) -> bool {
        match left.kind {
            Kind::Folder | Kind::File => self.path_can_go(Path::new(&left.path), others),
            Kind::Key => key_can_go(&left.path),
            Kind::Value => left.name.is_some() && value_can_go(&left.path),
            Kind::Service => is_service(&left.path),
            Kind::Task => {
                let path = left.path.to_lowercase();
                path.starts_with('\\') && path.len() > 1 && !path.starts_with(r"\microsoft\")
            }
        }
    }

    /// What the name says. That it is not a link is seen when it is opened.
    pub fn path_can_go(&self, path: &Path, others: &[PathBuf]) -> bool {
        if super::installed::whole(&path.to_string_lossy()).as_deref() != Some(path) {
            return false;
        }
        if path.parent().is_none() {
            return false;
        }
        let ends = |end: &str| path.extension().is_some_and(|e| e.eq_ignore_ascii_case(end));
        // the traces that Windows keeps to open programs sooner
        let traces = self.windows.join("Prefetch");
        if ends("pf") && path.parent().is_some_and(|folder| low(folder) == low(&traces)) {
            return true;
        }
        // of another person, who has not been asked
        let people = self.home.parent();
        if people.is_some_and(|people| is_inside(path, people)) && !is_inside(path, &self.home) {
            return false;
        }
        // the shortcuts of the Start menu are inside a folder of Windows
        let is_shortcut = ends("lnk") && !is_inside(path, &self.windows);
        if !is_shortcut && self.whole.iter().any(|folder| is_inside(path, folder)) {
            return false;
        }
        !self.stay.iter().chain(others).any(|folder| is_inside(folder, path))
    }
}

fn matches(pattern: &str, text: &str) -> bool {
    Regex::new(&format!("(?i)^{pattern}$")).is_ok_and(|regex| regex.is_match(text))
}

const SOFTWARE: &str = r"(HKLM|HKCU):\\SOFTWARE\\";

pub fn is_service(name: &str) -> bool {
    !name.is_empty() && !name.contains(['\\', '/', '*', '?']) && !name.chars().all(|c| c == '.')
}

pub fn value_can_go(key: &str) -> bool {
    matches(
        &format!(r"{SOFTWARE}(WOW6432Node\\)?Microsoft\\Windows\\CurrentVersion\\Run(Once)?"),
        key,
    ) || key.eq_ignore_ascii_case(super::left::FIREWALL)
}

pub fn key_can_go(key: &str) -> bool {
    const OF_WINDOWS: &str = r"CLSID|Interface|TypeLib|AppID|Applications|WOW6432Node|Directory|Drive|Folder|AllFilesystemObjects|Network|Installer|Local Settings|MIME|PROTOCOLS|SystemFileAssociations|Extensions|ActivatableClasses|AppX[^\\]*|Media Type|Unknown|[a-z0-9]{2,6}file|InternetShortcut|CompressedFolder|Paint\.Picture|PhotoViewer\.[^\\]*|WMP11\.[^\\]*|https?|ftp|mailto|tel|sms|file|ms-[^\\]*";
    const NOT_MAKERS: &str = "Microsoft|Classes|Policies|WOW6432Node|Clients|RegisteredApplications|ODBC|OEM|Windows|OpenSSH|AppDataLow|Partner|Setup|SyncIntegrationClients|OptiEleven|Khronos";
    /// Their own key has also the ones of the drivers.
    const OF_DRIVERS: &str = "Intel|AMD|NVIDIA Corporation|Realtek";
    if key.contains(['*', '?'])
        || key.contains(r"\\")
        || key.contains(r"\.\")
        || key.contains(r"\..")
    {
        return false;
    }
    let is = |rest: &str| matches(&format!("{SOFTWARE}{rest}"), key);
    let one = r"[^\\]+";
    if is(&format!(
        r"(WOW6432Node\\)?Microsoft\\Windows\\CurrentVersion\\(Uninstall|App Paths)\\{one}"
    )) || is(r"(WOW6432Node\\)?Classes\\(WOW6432Node\\)?CLSID\\\{[0-9A-F-]{36}\}")
    {
        return true;
    }
    if is(&format!(r"Classes\\(Applications\\{one}|[^\\.*{{][^\\]*)")) {
        return !is(&format!(r"Classes\\({OF_WINDOWS})"));
    }
    let service = service_key("").replace('\\', r"\\");
    if matches(&format!("{service}{one}"), key) {
        return true;
    }
    // the ones of 32 bits are in a place of their own, with the same makers
    let rest = key.split_once(':').map_or("", |(_, rest)| rest).to_lowercase();
    let rest = rest.strip_prefix(r"\software\").unwrap_or_default();
    let rest = rest.strip_prefix(r"wow6432node\").unwrap_or(rest);
    if is(r"[^\\]+(\\[^\\]+){0,2}") && matches(&format!(r"{one}(\\{one})?"), rest) {
        return !matches(&format!(r"({NOT_MAKERS})(\\.*)?"), rest)
            && !matches(&format!("({OF_DRIVERS})"), rest);
    }
    false
}
