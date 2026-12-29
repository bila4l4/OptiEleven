//! The texts of the program in the language of the person. In the code they are in Spanish; the other languages are in
//! `OptiEleven/lang`, which goes inside the program.

use std::collections::HashMap;

use regex_lite::{Captures, Regex};
use serde::Deserialize;
use windows::Win32::Globalization::{
    GetUserDefaultUILanguage, LCIDToLocaleName, LOCALE_ALLOW_NEUTRAL_NAMES,
};

use crate::catalog::Text;

pub const LANGUAGES: [&str; 4] = ["es", "en", "fr", "ar"];

/// Each one in its own language, in the same order, so that anybody finds theirs.
pub const LANGUAGE_NAMES: [&str; 4] = ["Español", "English", "Français", "العربية"];

#[derive(Default, Deserialize)]
struct File {
    #[serde(default)]
    strings: HashMap<String, String>,
    /// A regular expression and what it becomes: `$1` is a piece as it is, and `@1` a piece that is translated too.
    #[serde(default)]
    patterns: Vec<(String, String)>,
}

pub struct Words {
    language: &'static str,
    strings: HashMap<String, String>,
    patterns: Vec<(Regex, String)>,
    piece: Regex,
    problems: Vec<String>,
}

impl Words {
    /// One that is not in `LANGUAGES` is English.
    pub fn new(language: &str) -> Self {
        let (language, text) = match language {
            "es" => ("es", "{}"),
            "fr" => ("fr", include_str!("../../../OptiEleven/lang/fr.json")),
            "ar" => ("ar", include_str!("../../../OptiEleven/lang/ar.json")),
            _ => ("en", include_str!("../../../OptiEleven/lang/en.json")),
        };
        let mut problems = Vec::new();
        let file: File =
            serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_else(|e| {
                problems.push(e.to_string());
                File::default()
            });
        let mut patterns = Vec::new();
        for (pattern, becomes) in file.patterns {
            match Regex::new(&pattern) {
                Ok(pattern) => patterns.push((pattern, becomes)),
                Err(e) => problems.push(format!("{pattern}: {e}")),
            }
        }
        let piece = Regex::new(r"([$@])(\d)").expect("a constant");
        Self { language, strings: file.strings, patterns, piece, problems }
    }

    pub fn language(&self) -> &'static str {
        self.language
    }

    pub fn right_to_left(&self) -> bool {
        self.language == "ar"
    }

    /// What could not be read of its file.
    pub fn problems(&self) -> &[String] {
        &self.problems
    }

    /// Line by line. One that is not translated stays in Spanish.
    pub fn t(&self, text: &str) -> String {
        let line = |line: &str| self.line(line).unwrap_or_else(|| line.into());
        text.lines().map(line).collect::<Vec<_>>().join("\n")
    }

    /// `{0}`, `{1}`... are changed for `parts` after translating.
    pub fn with(&self, text: &str, parts: &[&str]) -> String {
        let text = self.t(text);
        let mut out = String::with_capacity(text.len());
        let mut rest = text.as_str();
        while let Some(start) = rest.find('{') {
            let part = rest[start + 1..].split_once('}').and_then(|(number, after)| {
                Some((parts.get(number.parse::<usize>().ok()?)?, after))
            });
            let Some((part, after)) = part else { break };
            out.push_str(&rest[..start]);
            out.push_str(part);
            rest = after;
        }
        out + rest
    }

    /// Of a tweak, which brings its Spanish and its English.
    pub fn of(&self, text: &Text) -> String {
        let spanish = text.0.get("es").map_or("", String::as_str);
        match text.0.get(self.language) {
            Some(text) => text.clone(),
            None => self.t(spanish),
        }
    }

    pub fn has(&self, text: &str) -> bool {
        self.language == "es" || text.lines().all(|line| self.line(line).is_some())
    }

    fn line(&self, text: &str) -> Option<String> {
        if let Some(translated) = self.strings.get(text) {
            return Some(translated.clone());
        }
        self.patterns.iter().find_map(|(pattern, becomes)| {
            let found = pattern.captures(text)?;
            let put = |piece: &Captures| {
                let number = piece[2].parse().unwrap_or(0);
                let part = found.get(number).map_or("", |part| part.as_str());
                if &piece[1] == "@" { self.t(part) } else { part.into() }
            };
            Some(self.piece.replace_all(becomes, put).into_owned())
        })
    }
}

/// The one that the person chose; if not, the one of Windows (`es-ES`) if there is a translation; if not, English.
pub fn language(saved: Option<&str>, windows: &str) -> &'static str {
    let find = |code: &str| LANGUAGES.into_iter().find(|l| l.eq_ignore_ascii_case(code));
    let windows = windows.split('-').next().unwrap_or_default();
    saved.and_then(find).or_else(|| find(windows)).unwrap_or("en")
}

/// The language of Windows, like `es-ES`.
pub fn windows_language() -> String {
    let mut name = [0; 85];
    // SAFETY: the buffer is of the size that Windows says that is enough.
    let long = unsafe {
        LCIDToLocaleName(
            GetUserDefaultUILanguage().into(),
            Some(&mut name),
            LOCALE_ALLOW_NEUTRAL_NAMES,
        )
    };
    String::from_utf16_lossy(&name[..usize::try_from(long).unwrap_or(1).saturating_sub(1)])
}
