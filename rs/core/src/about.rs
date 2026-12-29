//! What a program says of itself: its name and who made it. It is not proof of anything: for that there is the signature.

use std::path::Path;

use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::core::HSTRING;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    pub name: Option<String>,
    pub maker: Option<String>,
}

pub fn about(path: &Path) -> About {
    read(path).unwrap_or_default()
}

fn read(path: &Path) -> Option<About> {
    /// None says more than this.
    const LONGEST: u32 = 4 * 1024 * 1024;
    let path = HSTRING::from(path);
    // SAFETY: the buffer has the size that Windows said, and lives until the end of the function.
    let block = unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 || size > LONGEST {
            return None;
        }
        let mut block = vec![0_u8; size as usize];
        GetFileVersionInfoW(&path, None, size, block.as_mut_ptr().cast()).ok()?;
        block
    };
    // the languages that it says it has, and the two that most of them really have
    let said = value(&block, r"\VarFileInfo\Translation").unwrap_or_default();
    let said = said.as_chunks::<4>().0.iter().map(|four| {
        let half = |a, b| u16::from_le_bytes([a, b]);
        format!("{:04x}{:04x}", half(four[0], four[1]), half(four[2], four[3]))
    });
    let mut languages: Vec<String> = said.collect();
    languages.extend(["040904b0".into(), "040904e4".into()]);
    let text = |what: &str| {
        languages.iter().find_map(|language| {
            let bytes = value(&block, &format!(r"\StringFileInfo\{language}\{what}"))?;
            let units: Vec<u16> =
                bytes.as_chunks::<2>().0.iter().map(|two| u16::from_le_bytes(*two)).collect();
            let text = String::from_utf16_lossy(units.split(|unit| *unit == 0).next()?);
            let text = clean(&text);
            (!text.is_empty()).then_some(text)
        })
    };
    Some(About {
        name: text("FileDescription").or_else(|| text("ProductName")),
        maker: text("CompanyName"),
    })
}

/// Without what could change how the rest is read, and not too long.
fn clean(text: &str) -> String {
    const MOST: usize = 80;
    let text = crate::check::rules::clean(text.trim());
    text.chars().take(MOST).collect()
}

fn value(block: &[u8], what: &str) -> Option<Vec<u8>> {
    let (mut place, mut size) = (std::ptr::null_mut(), 0);
    let is_text = what.starts_with(r"\StringFileInfo");
    // SAFETY: Windows gives a place inside the block, and how much there is in it.
    unsafe {
        let what = HSTRING::from(what);
        let found = VerQueryValueW(block.as_ptr().cast(), &what, &mut place, &mut size);
        if !found.as_bool() || place.is_null() || size == 0 {
            return None;
        }
        // for the texts it is a number of letters
        let size = size as usize * if is_text { 2 } else { 1 };
        let start = (place as usize).checked_sub(block.as_ptr() as usize)?;
        block.get(start..(start + size).min(block.len())).map(<[u8]>::to_vec)
    }
}
