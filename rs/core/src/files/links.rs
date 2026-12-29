//! The addresses of VirusTotal. Nothing else goes into them.

const SITE: &str = "https://www.virustotal.com";

/// In small letters. `None`: it is not a SHA-256.
pub fn sha256(text: &str) -> Option<String> {
    let right = text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit());
    right.then(|| text.to_ascii_lowercase())
}

/// Where the program asks.
pub fn api_url(sha: &str) -> Option<String> {
    Some(format!("{SITE}/api/v3/files/{}", sha256(sha)?))
}

/// What the person sees in the browser.
pub fn page_url(sha: &str) -> Option<String> {
    Some(format!("{SITE}/gui/file/{}", sha256(sha)?))
}

/// The page with what VirusTotal knows of a link, a domain or an IP. `None`: it is not one of them.
pub fn search_url(text: &str) -> Option<String> {
    const MOST: usize = 2048;
    // what goes after # never reaches a web server and can be private
    let text = text.split('#').next().unwrap_or_default().trim();
    if text.is_empty() || text.chars().count() > MOST || text.contains(char::is_whitespace) {
        return None;
    }
    let mut url = format!("{SITE}/gui/search/");
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            url.push(char::from(byte));
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    Some(url)
}
