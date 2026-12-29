//! The programs that open with Windows.

use std::path::Path;

/// The program of a command, without what goes after it. It can come without quotation marks and with spaces.
pub fn program(command: &str) -> Option<String> {
    const ENDINGS: [&str; 9] =
        [".exe", ".com", ".bat", ".cmd", ".scr", ".vbs", ".js", ".ps1", ".lnk"];
    let command = command.trim();
    if let Some(rest) = command.strip_prefix('"') {
        return rest.split('"').next().filter(|path| !path.is_empty()).map(str::to_string);
    }
    // where an ending is followed by a space or by nothing, the first one
    let lower = command.to_ascii_lowercase();
    let ends = ENDINGS.iter().flat_map(|ending| {
        lower.match_indices(ending).map(|(at, found)| at + found.len()).collect::<Vec<_>>()
    });
    let end = ends.filter(|end| lower[*end..].chars().next().is_none_or(char::is_whitespace)).min();
    let whole = || command.split_whitespace().next();
    end.map(|end| &command[..end]).or_else(whole).map(str::to_string)
}

/// What the Task Manager writes for one that the person turned off.
pub fn is_off(approved: &[u8]) -> bool {
    approved.first().is_some_and(|first| first & 1 == 1)
}

/// Its disk is there and the program is not.
pub fn is_gone(path: &Path, exists: &dyn Fn(&Path) -> bool) -> bool {
    let text = path.to_string_lossy();
    let root = text
        .get(..3)
        .filter(|root| root.as_bytes()[0].is_ascii_alphabetic() && root.ends_with(r":\"));
    let hidden = text.to_ascii_lowercase().contains(r"\windowsapps\");
    root.is_some_and(|root| !hidden && exists(Path::new(root)) && !exists(path))
}
