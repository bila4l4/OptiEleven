//! Where the releases are, and what they have to say to be ours.

use super::Version;

const PAGE: &str = "https://github.com/bila4l4/OptiEleven/releases";
pub const ZIP: &str = "OptiEleven.zip";
pub const SETUP: &str = "OptiEleven-Setup.exe";
const SUMS: &str = "SHA256SUMS.txt";

/// It answers with the page of the newest release. It has no limit of questions, and asks for no account.
pub fn latest() -> String {
    format!("{PAGE}/latest")
}

/// The name of the version in the address of its page, if it is one of ours.
pub fn tag_of(address: &str) -> Option<String> {
    let tag = address.strip_prefix(PAGE)?.strip_prefix("/tag/")?;
    Version::parse(tag).map(|_| tag.into())
}

/// Where the files of a version are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub zip: String,
    pub setup: String,
    pub sums: String,
}

impl Release {
    /// Only the name of a version ends up in an address or in a path.
    pub fn of(tag: &str) -> Option<Self> {
        let version = Version::parse(tag)?;
        let file = |name: &str| format!("{PAGE}/download/{tag}/{name}");
        Some(Self { version, zip: file(ZIP), setup: file(SETUP), sums: file(SUMS) })
    }
}

/// The SHA-256 that `SHA256SUMS.txt` gives for the file `name`. If it gives two, neither is good.
pub fn hash_of(sums: &str, name: &str) -> Option<String> {
    let mut found = None;
    for line in sums.lines() {
        let Some((hash, rest)) = line.split_at_checked(64) else { continue };
        let file =
            rest.strip_prefix("  ").or_else(|| rest.strip_prefix(" *")).or(rest.strip_prefix(' '));
        let is_hash = hash.bytes().all(|b| b.is_ascii_hexdigit());
        if !is_hash || file.map(str::trim_end) != Some(name) {
            continue;
        }
        let hash = hash.to_lowercase();
        if found.as_ref().is_some_and(|before| *before != hash) {
            return None;
        }
        found = Some(hash);
    }
    found
}
