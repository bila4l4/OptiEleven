//! The picture that Windows shows for a program or a shortcut.

use std::path::Path;
use std::sync::Arc;

use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON, PrivateExtractIconsW};
use windows::core::{HSTRING, Interface, Result};

/// A PNG.
pub type Icon = Arc<[u8]>;

/// Large enough for a screen at 150 %.
const SIZE: i32 = 48;

struct Open(HICON);

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: made for this type and destroyed only here.
        let _ = unsafe { DestroyIcon(self.0) };
    }
}

/// `None`: the file is not there, or has none.
pub fn of(path: &Path) -> Option<Icon> {
    of_number(path, 0)
}

/// `number` is the one that programs write after the path: `app.exe,2`.
pub fn of_number(path: &Path, number: i32) -> Option<Icon> {
    if !path.is_absolute() || !path.is_file() {
        return None;
    }
    // SAFETY: only starts COM in this thread; the shell needs it.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let icon = inside(path, number).or_else(|| of_shell(path))?;
    png(&icon).ok()
}

/// The one that is inside a program, a library or an `.ico`.
fn inside(path: &Path, number: i32) -> Option<Open> {
    const LONGEST: usize = 260;
    let mut name = [0_u16; LONGEST];
    let letters: Vec<u16> = path.to_str()?.encode_utf16().collect();
    name.get_mut(..letters.len()).filter(|place| place.len() < LONGEST)?.copy_from_slice(&letters);
    let mut icons = [HICON::default()];
    // SAFETY: the place for the icon lives through the call, and the name ends in zero.
    let found =
        unsafe { PrivateExtractIconsW(&name, number, SIZE, SIZE, Some(&mut icons), None, 0) };
    (found == 1 && !icons[0].is_invalid()).then(|| Open(icons[0]))
}

/// The one of the Explorer: also for shortcuts and documents.
fn of_shell(path: &Path) -> Option<Open> {
    let mut about = SHFILEINFOW::default();
    let size = size_of::<SHFILEINFOW>() as u32;
    // SAFETY: the place for the answer has the size that is said.
    let found = unsafe {
        SHGetFileInfoW(
            &HSTRING::from(path),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut about),
            size,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    (found != 0 && !about.hIcon.is_invalid()).then(|| Open(about.hIcon))
}

fn png(icon: &Open) -> Result<Icon> {
    // SAFETY: everything lives through the calls.
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bitmap = wic.CreateBitmapFromHICON(icon.0)?;
        let out = CreateStreamOnHGlobal(Default::default(), true)?;
        let encoder = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&out, WICBitmapEncoderNoCache)?;
        let mut new = None;
        encoder.CreateNewFrame(&mut new, std::ptr::null_mut())?;
        let new = new.expect("it is there when the call goes well");
        new.Initialize(None)?;
        new.WriteSource(&bitmap, std::ptr::null())?;
        new.Commit()?;
        encoder.Commit()?;
        Ok(crate::picture::whole(&out.cast()?)?.into())
    }
}
