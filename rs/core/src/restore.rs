//! The restore point of Windows: before the first change of the day, or when the person asks for it.

use crate::system::{Kind, Level, Result, System};

const LAST: (&str, &str) = (r"HKLM:\SOFTWARE\OptiEleven", "RestorePoint");

/// Of the one that the person asks for.
pub const ID: &str = "point";

/// `making` is called before it starts, because it can take a minute. An error means that there is none for today.
pub fn once_a_day(sys: &mut dyn System, today: &str, making: &mut dyn FnMut()) -> Result<()> {
    if sys.reg(LAST.0, LAST.1).is_ok_and(|last| last.value == today) {
        return Ok(());
    }
    making();
    now(sys, today)
}

pub fn now(sys: &mut dyn System, today: &str) -> Result<()> {
    sys.restore_point()?;
    // without the date there will be another one with the next change: a nuisance, not a danger
    if let Err(e) = sys.set_reg(LAST.0, LAST.1, &today.into(), Kind::String) {
        sys.log(Level::Warn, &e.message);
    }
    Ok(())
}
