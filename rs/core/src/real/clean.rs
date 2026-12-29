//! Cleaning what is of Windows.

use windows::Win32::System::Services::SERVICE_START;

use super::{Service, dependents, is_service_running, run_program, stop_one, system_folder};
use crate::clean::places::Places;
use crate::clean::{self, Junk, Side};
use crate::system::{Error, Result};

pub fn run(junk: Junk, gone: &mut dyn FnMut(u64)) -> Result<u64> {
    let places = Places::of_this_pc()?;
    match junk {
        Junk::Updates => {
            if clean::is_updating() {
                return Err(Error::new("Windows se está actualizando. Prueba cuando termine."));
            }
            // they keep some of the files open. Only what was running starts again.
            let _stopped = Stopped::new(&["wuauserv", "bits"]);
            clean::clean(junk, Side::Windows, &places, gone)
        }
        Junk::Delivery => {
            // its files have their own service and their own list: Windows only offers this command
            let measure = || clean::measure(junk, Side::Windows, &places).unwrap_or(0);
            let before = measure();
            let powershell = system_folder()?.join(r"WindowsPowerShell\v1.0\powershell.exe");
            let command = "$ErrorActionPreference='Stop'; Delete-DeliveryOptimizationCache -Force";
            run_program(&powershell, &["-NoProfile", "-NonInteractive", "-Command", command])?;
            let freed = before.saturating_sub(measure());
            gone(freed);
            Ok(freed)
        }
        _ => clean::clean(junk, Side::Windows, &places, gone),
    }
}

/// Services that start again when this ends, however it ends.
struct Stopped(Vec<String>);

impl Stopped {
    fn new(names: &[&str]) -> Self {
        let running = names.iter().filter(|name| is_service_running(name));
        let mut all = Vec::new();
        for name in running {
            let mut these = dependents(name);
            these.push((*name).to_string());
            for service in these {
                // one that does not stop only means that the files that it uses stay
                let _ = stop_one(&service);
                all.push(service);
            }
        }
        Self(all)
    }
}

impl Drop for Stopped {
    fn drop(&mut self) {
        // the ones that need others go after them
        for name in self.0.iter().rev() {
            let _ = Service::open(name, SERVICE_START).and_then(|service| service.start());
        }
    }
}
