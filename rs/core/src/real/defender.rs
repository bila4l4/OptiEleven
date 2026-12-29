//! What OptiEleven asks to Microsoft Defender. It never turns anything of it off.

use std::time::{Duration, Instant};

use windows::Win32::System::Variant::VARIANT;

use super::run_program;
use crate::check::rules::DefenderJob;
use crate::files::read::program;
use crate::system::{Error, Result};
use crate::wmi;

const PLACE: &str = r"ROOT\Microsoft\Windows\Defender";

pub fn run(job: DefenderJob) -> Result<()> {
    match job {
        DefenderJob::On => turn_on(),
        DefenderJob::Update => command(&["-SignatureUpdate"])
            .map_err(|_| Error::new("Defender no ha podido actualizarse. Mira si hay Internet.")),
        DefenderJob::Scan => scan(),
    }
}

fn command(arguments: &[&str]) -> Result<()> {
    let program =
        program().ok_or_else(|| Error::new("Este Windows no tiene Microsoft Defender."))?;
    run_program(&program, arguments)
}

fn is_watching() -> bool {
    let names = ["RealTimeProtectionEnabled"];
    wmi::read(PLACE, "MSFT_MpComputerStatus", names)
        .is_ok_and(|[on]| bool::try_from(&on).unwrap_or(false))
}

/// Windows can say yes and do nothing: its protection against changes, a company or another antivirus do not let it.
fn turn_on() -> Result<()> {
    const WAIT: Duration = Duration::from_secs(10);
    const EACH: Duration = Duration::from_millis(500);
    let off = [("DisableRealtimeMonitoring", VARIANT::from(false))];
    let _ = wmi::call(PLACE, "MSFT_MpPreference", "Set", &off);
    let start = Instant::now();
    while start.elapsed() < WAIT {
        if is_watching() {
            return Ok(());
        }
        std::thread::sleep(EACH);
    }
    Err(Error::new("Windows no la ha dejado encender. Ábrela en Seguridad de Windows."))
}

/// The quick one. Defender takes away what it finds.
fn scan() -> Result<()> {
    let scanned = command(&["-Scan", "-ScanType", "1"]);
    if active() > 0 {
        let _ = wmi::call(PLACE, "MSFT_MpThreat", "Remove", &[]);
        if active() > 0 {
            return Err(Error::new("Sigue habiendo una amenaza. Ábrela en Seguridad de Windows."));
        }
        return Ok(());
    }
    scanned.map_err(|_| Error::new("Defender no ha podido terminar el examen. Prueba otra vez."))
}

fn active() -> usize {
    let threats = wmi::all(PLACE, "MSFT_MpThreat", ["IsActive"]).unwrap_or_default();
    threats.iter().filter(|[active]| bool::try_from(active).unwrap_or(false)).count()
}
