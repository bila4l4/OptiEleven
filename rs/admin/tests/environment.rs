//! Alone in its program, because it changes the variables of all of it.

use std::env::var;

#[test]
fn nothing_of_the_person_stays() {
    // SAFETY: the only test of this program, and nothing else runs.
    unsafe {
        std::env::set_var("COR_PROFILER", "{x}");
        std::env::set_var("PATH", r"C:\bad");
        std::env::set_var("SystemRoot", r"C:\bad");
        std::env::set_var("TEMP", r"C:\bad");
    }
    optieleven_admin::environment::renew().unwrap();
    assert!(var("COR_PROFILER").is_err());
    assert_eq!(var("COR_ENABLE_PROFILING").as_deref(), Ok("0"));
    assert!(var("SystemRoot").unwrap().eq_ignore_ascii_case(r"C:\Windows"));
    assert!(var("ComSpec").unwrap().to_lowercase().ends_with(r"\system32\cmd.exe"));
    let path = var("PATH").unwrap().to_lowercase();
    assert!(path.contains(r"\windows\system32") && !path.contains("bad"), "{path}");
    let profile = var("USERPROFILE").unwrap();
    for name in ["LOCALAPPDATA", "APPDATA", "TEMP", "TMP"] {
        assert!(var(name).unwrap().starts_with(&profile), "{name}");
    }
    assert!(!var("ProgramFiles").unwrap().is_empty());
    assert!(!var("USERNAME").unwrap().is_empty());
}
