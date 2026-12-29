//! What `MpCmdRun.exe` says, with the same rules as 2.9.

use regex_lite::Regex;

use super::answer::Defender;

/// Whether it is the antivirus in charge. `mode` is empty in the versions of Windows that do not have it.
pub fn is_active(enabled: bool, mode: &str) -> bool {
    enabled && matches!(mode, "" | "Normal")
}

/// 0 is clean and 2 is a threat, but 2 also comes when it could not look at the file.
pub fn read(code: Option<i32>, output: &str) -> Defender {
    match code {
        Some(0) => Defender::Clean,
        Some(2) => match threat(output) {
            None if output.contains("Failed with hr") => Defender::Failed,
            name => Defender::Threat(name),
        },
        _ => Defender::Failed,
    }
}

/// Like `Virus:DOS/EICAR_Test_File`. The word before it is in the language of Windows, and the name is not.
fn threat(output: &str) -> Option<String> {
    let regex = Regex::new(r"(?m)(?:^|\s)([A-Za-z]+:[A-Za-z0-9]+/[^\s]+)").expect("written here");
    Some(regex.captures(output)?[1].to_string())
}
