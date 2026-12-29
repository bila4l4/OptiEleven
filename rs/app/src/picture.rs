//! The cover of a game: cut to its place, small, and with the colour that is seen the most. A picture comes from outside, so
//! only JPEG and PNG are opened, and none that says it is enormous.

use std::sync::Arc;

use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::{
    CreateStreamOnHGlobal, IPropertyBag2, PROPBAG2,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, IStream,
    STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{Interface, PWSTR, Result, w};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// A small JPEG.
    pub image: Arc<[u8]>,
    pub color: (u8, u8, u8),
}

/// `None`: it is not a picture, or not one of a store.
pub fn thumbnail(bytes: &[u8], width: u32, height: u32) -> Option<Picture> {
    let known = bytes.starts_with(&[0xff, 0xd8, 0xff]) || bytes.starts_with(b"\x89PNG\r\n\x1a\n");
    if !known {
        return None;
    }
    small(bytes, Some((width, height))).ok().flatten()
}

fn small(bytes: &[u8], size: Option<(u32, u32)>) -> Result<Option<Picture>> {
    const LONGEST: u32 = 8000;
    // SAFETY: every slice and number lives through its call, and WIC keeps `bytes` only while the stream is alive, which is
    // less than this function.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = wic.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let decoder =
            wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let (mut wide, mut high) = (0, 0);
        frame.GetSize(&mut wide, &mut high)?;
        if wide == 0 || high == 0 || wide > LONGEST || high > LONGEST {
            return Ok(None);
        }
        let (width, height) = size.unwrap_or((wide, high));

        // the middle part with the shape of its place
        let (wide_64, high_64) = (u64::from(wide), u64::from(high));
        let cut_wide = wide_64.min(high_64 * u64::from(width) / u64::from(height)).max(1) as u32;
        let cut_high = high_64.min(wide_64 * u64::from(height) / u64::from(width)).max(1) as u32;
        let clipper = wic.CreateBitmapClipper()?;
        let place = WICRect {
            X: ((wide - cut_wide) / 2).cast_signed(),
            Y: ((high - cut_high) / 2).cast_signed(),
            Width: cut_wide.cast_signed(),
            Height: cut_high.cast_signed(),
        };
        clipper.Initialize(&frame, &place)?;
        let scaler = wic.CreateBitmapScaler()?;
        scaler.Initialize(&clipper, width, height, WICBitmapInterpolationModeFant)?;
        let plain = wic.CreateFormatConverter()?;
        plain.Initialize(
            &scaler,
            &GUID_WICPixelFormat24bppBGR,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let line = (width * 3).next_multiple_of(4);
        let mut pixels = vec![0_u8; line as usize * height as usize];
        // the picture is read here: one that is broken fails now
        plain.CopyPixels(std::ptr::null(), line, &mut pixels)?;
        let rows = pixels.chunks_exact(line as usize).map(|row| &row[..width as usize * 3]);
        let color = seen_color(rows.flat_map(|row| row.as_chunks::<3>().0));

        let out = CreateStreamOnHGlobal(Default::default(), true)?;
        let encoder = wic.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
        encoder.Initialize(&out, WICBitmapEncoderNoCache)?;
        let mut new = None;
        let mut options: Option<IPropertyBag2> = None;
        encoder.CreateNewFrame(&mut new, &mut options)?;
        let new = new.expect("it is there when the call goes well");
        if let Some(options) = &options {
            let quality = PROPBAG2 {
                pstrName: PWSTR(w!("ImageQuality").as_ptr().cast_mut()),
                ..Default::default()
            };
            options.Write(1, &quality, &VARIANT::from(0.85_f32))?;
        }
        new.Initialize(options.as_ref())?;
        new.SetSize(width, height)?;
        let mut format = GUID_WICPixelFormat24bppBGR;
        new.SetPixelFormat(&mut format)?;
        new.WritePixels(height, line, &pixels)?;
        new.Commit()?;
        encoder.Commit()?;
        Ok(Some(Picture { image: whole(&out.cast()?)?.into(), color }))
    }
}

pub(crate) fn whole(stream: &IStream) -> Result<Vec<u8>> {
    // SAFETY: the buffer has the size that is said, and all lives through the calls.
    unsafe {
        let mut about = STATSTG::default();
        stream.Stat(&mut about, STATFLAG_NONAME)?;
        let mut bytes = vec![0_u8; about.cbSize as usize];
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut read = 0;
        stream.Read(bytes.as_mut_ptr().cast(), bytes.len() as u32, Some(&mut read)).ok()?;
        bytes.truncate(read as usize);
        Ok(bytes)
    }
}

/// The average of the hue that weighs the most. Gray, black and white weigh almost nothing, so they win only when there is
/// nothing else.
fn seen_color<'a>(pixels: impl Iterator<Item = &'a [u8; 3]>) -> (u8, u8, u8) {
    const HUES: usize = 18;
    // the weight, and the sums of red, green and blue; the last one is for gray
    let mut hues = [[0.0_f64; 4]; HUES + 1];
    for &[b, g, r] in pixels {
        let [r, g, b] = [r, g, b].map(f64::from);
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let range = most - least;
        let (hue, weight) = if range < 24.0 {
            (HUES, 0.02)
        } else {
            let sixth = match () {
                () if most == r => (g - b) / range + 6.0,
                () if most == g => (b - r) / range + 8.0,
                () => (r - g) / range + 10.0,
            };
            ((sixth % 6.0 / 6.0 * HUES as f64) as usize % HUES, range / 255.0)
        };
        for (sum, value) in hues[hue].iter_mut().zip([1.0, r, g, b]) {
            *sum += weight * value;
        }
    }
    let best = hues.iter().max_by(|a, b| a[0].total_cmp(&b[0])).expect("there are some");
    let part = |sum: f64| if best[0] > 0.0 { (sum / best[0]).round() as u8 } else { 0 };
    (part(best[1]), part(best[2]), part(best[3]))
}

/// A picture of one colour, for the tests and the made-up store.
pub fn plain_jpeg(width: u32, height: u32, [r, g, b]: [u8; 3]) -> Vec<u8> {
    painted_jpeg(width, height, |_, _| [r, g, b]).expect("it is well made")
}

/// A picture with the colour that is said for each point.
pub fn painted_jpeg(
    width: u32,
    height: u32,
    color: impl Fn(u32, u32) -> [u8; 3],
) -> Option<Vec<u8>> {
    let line = (width * 3).next_multiple_of(4);
    let mut bytes = b"BM".to_vec();
    bytes.extend((54 + line * height).to_le_bytes());
    bytes.extend([0; 4]);
    bytes.extend(54_u32.to_le_bytes());
    bytes.extend(40_u32.to_le_bytes());
    bytes.extend(width.to_le_bytes());
    bytes.extend(height.to_le_bytes());
    bytes.extend([1, 0, 24, 0]);
    bytes.extend([0; 24]);
    // from the bottom line to the top one
    for y in (0..height).rev() {
        let start = bytes.len();
        for x in 0..width {
            let [r, g, b] = color(x, y);
            bytes.extend([b, g, r]);
        }
        bytes.resize(start + line as usize, 0);
    }
    small(&bytes, None).ok().flatten().map(|picture| picture.image.to_vec())
}
