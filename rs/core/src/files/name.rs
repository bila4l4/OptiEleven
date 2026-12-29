//! What a file is, and whether its name hides it.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Windows runs it.
    Program,
    /// It can carry programs inside.
    Package,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trick {
    /// `invoice.pdf.exe`: Windows hides the last part, and it looks like a document.
    Double,
    /// A program with the name of a photo or a document.
    Content,
    /// A character that is not seen and writes the name backwards.
    Turned,
    /// Many spaces, so that the ending is out of sight.
    Spaces,
}

const PROGRAMS: [&str; 23] = [
    "exe", "scr", "com", "pif", "bat", "cmd", "ps1", "vbs", "vbe", "js", "jse", "wsf", "hta",
    "msi", "msix", "appx", "lnk", "jar", "reg", "cpl", "dll", "sys", "msp",
];
const PACKAGES: [&str; 11] =
    ["zip", "rar", "7z", "iso", "img", "vhd", "cab", "docm", "xlsm", "pptm", "url"];
/// What nobody expects to be a program.
const DOCUMENTS: [&str; 26] = [
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "rtf", "txt", "csv", "jpg", "jpeg",
    "png", "gif", "webp", "bmp", "heic", "mp3", "wav", "flac", "mp4", "mkv", "avi", "mov", "html",
];

fn ending(name: &str) -> Option<String> {
    let (rest, end) = name.rsplit_once('.')?;
    (!rest.is_empty()).then(|| end.trim().to_lowercase())
}

fn is_in(list: &[&str], end: Option<&str>) -> bool {
    end.is_some_and(|end| list.contains(&end))
}

/// The beginning of the programs of Windows. A text can start with the same two letters, but has no zeros.
fn starts_as_program(head: &[u8]) -> bool {
    head.starts_with(b"MZ") && head.iter().take(64).any(|byte| *byte == 0)
}

pub fn kind(name: &str, head: &[u8]) -> Kind {
    let end = ending(name);
    if is_in(&PROGRAMS, end.as_deref()) || starts_as_program(head) {
        Kind::Program
    } else if is_in(&PACKAGES, end.as_deref()) {
        Kind::Package
    } else {
        Kind::Other
    }
}

/// The marks that nobody sees and that write the text after them the other way round.
fn turns(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// The name without those marks, so that its real ending is at the end.
pub fn shown(name: &str) -> String {
    name.replace(turns, "")
}

pub fn trick(name: &str, head: &[u8], from_internet: bool) -> Option<Trick> {
    const MANY_SPACES: &str = "     ";
    let end = ending(name);
    let is_program = is_in(&PROGRAMS, end.as_deref());
    if name.contains(turns) {
        return Some(Trick::Turned);
    }
    if is_program {
        let rest = name.rsplit_once('.').map_or(name, |(rest, _)| rest);
        if rest.contains(MANY_SPACES) {
            return Some(Trick::Spaces);
        }
        // Windows calls the shortcut to a photo `photo.jpg.lnk`
        let own = !from_internet && matches!(end.as_deref(), Some("lnk"));
        return (!own && is_in(&DOCUMENTS, ending(rest).as_deref())).then_some(Trick::Double);
    }
    (is_in(&DOCUMENTS, end.as_deref()) && starts_as_program(head)).then_some(Trick::Content)
}
