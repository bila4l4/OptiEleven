//! Two editions come from the same code: the whole one, of the website, and the one of the Microsoft Store.
//!
//! What the Store installs cannot ask for administrator permission, and only itself sees what it writes in the
//! registry: a setting of Windows would change nothing. So that edition does not show the settings, nor anything else
//! that needs the administrator program, the icon beside the clock or our updater. `--features store` makes it.

use optieleven_core::check::facts::Facts;
use optieleven_core::check::rules::{Fix, Place, Report, report};

pub const STORE: bool = cfg!(feature = "store");

/// The report of the check, with buttons that this edition can keep.
pub fn report_of(facts: &Facts) -> Report {
    let mut report = report(facts);
    if STORE {
        for point in &mut report.points {
            point.fix = point.fix.take().map(without_permission);
        }
    }
    report
}

/// What only an administrator can do, the person does it in Windows.
fn without_permission(fix: Fix) -> Fix {
    match fix {
        Fix::Defender(_) => Fix::Open(Place::Security),
        Fix::Startup { .. } | Fix::Openings => Fix::Open(Place::StartupApps),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use optieleven_core::check::rules::DefenderJob;

    use super::*;

    #[test]
    fn what_needs_permission_is_done_in_windows() {
        for job in [DefenderJob::On, DefenderJob::Update, DefenderJob::Scan] {
            assert_eq!(without_permission(Fix::Defender(job)), Fix::Open(Place::Security));
        }
        assert_eq!(without_permission(Fix::Openings), Fix::Open(Place::StartupApps));
        let other = Fix::Open(Place::Updates);
        assert_eq!(without_permission(other.clone()), other);
    }
}
