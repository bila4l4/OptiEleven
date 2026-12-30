//! How the bar looks.

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{HSTRING, Interface, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::place::{BUTTONS, Button, HEIGHT, WIDTH, spot};
use crate::sheet::{Sheet, brush, letters, rounded};

const ICON: f32 = 28.0;

fn picture(button: Button) -> &'static [u8] {
    match button {
        Button::Free => include_bytes!("../../app/assets/icons/memory.svg"),
        Button::Cut => include_bytes!("../../app/assets/icons/scissors.svg"),
        Button::Open => include_bytes!("../../app/assets/icons/rocket.svg"),
    }
}

pub struct Paint {
    sheet: Sheet,
    letters: IDWriteTextFormat,
}

impl Paint {
    pub fn new() -> Result<Self> {
        let letters = letters(w!("Segoe UI Variable Text"), 11.0)?;
        // SAFETY: no pointers.
        unsafe { letters.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)? };
        Ok(Self { sheet: Sheet::new()?, letters })
    }

    /// `size`: in pixels.
    pub fn draw(
        &mut self,
        window: HWND,
        size: (i32, i32),
        dpi: u32,
        used: f64,
        hot: Option<Button>,
    ) -> Result<()> {
        let letters = &self.letters;
        self.sheet.show(window, size, dpi, 1.0, |sheet, on| strokes(sheet, on, letters, used, hot))
    }
}

fn strokes(
    sheet: &Sheet,
    target: &ID2D1DCRenderTarget,
    letters: &IDWriteTextFormat,
    used: f64,
    hot: Option<Button>,
) -> Result<()> {
    // SAFETY: the target has where to draw, and everything lives until its end.
    unsafe {
        let brush = |rgb: u32, a: f32| brush(target, rgb, a);
        let card = rounded(0.5, 0.5, WIDTH - 0.5, HEIGHT - 0.5, 14.0);
        target.FillRoundedRectangle(&card, &brush(0x1f2322, 0.96)?);
        target.DrawRoundedRectangle(&card, &brush(0xffffff, 0.14)?, 1.0, None);

        // the memory
        let (x, y, radius) = (WIDTH / 2.0, 30.0, 18.0);
        let ring = D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: radius, radiusY: radius };
        target.DrawEllipse(&ring, &brush(0xffffff, 0.16)?, 4.0, None);
        let used = used.clamp(0.01, 0.999) as f32;
        let tone = if used >= 0.85 { 0xffa65c } else { 0x55cdbf };
        let arc = sheet.arc((x, y), radius, 0.0, used * std::f32::consts::TAU)?;
        target.DrawGeometry(&arc, &brush(tone, 1.0)?, 4.0, &sheet.round);
        let text = HSTRING::from(format!("{}", (used * 100.0).round()));
        let place = D2D_RECT_F { left: 0.0, top: y - 12.0, right: WIDTH, bottom: y + 11.0 };
        target.DrawText(
            &text,
            letters,
            &place,
            &brush(0xffffff, 1.0)?,
            D2D1_DRAW_TEXT_OPTIONS_NONE,
            DWRITE_MEASURING_MODE_NATURAL,
        );

        let svg: ID2D1DeviceContext5 = target.cast()?;
        for button in BUTTONS {
            let (left, top, side) = spot(button);
            if hot == Some(button) {
                let back = rounded(left, top, left + side, top + side, 9.0);
                target.FillRoundedRectangle(&back, &brush(0xffffff, 0.12)?);
            }
            let stream = SHCreateMemStream(Some(picture(button)));
            let size = D2D_SIZE_F { width: ICON, height: ICON };
            let drawing = svg.CreateSvgDocument(stream.as_ref(), size)?;
            // the drawing says its own size: only what it holds has to fit
            let root = drawing.GetRoot()?;
            let _ = root.RemoveAttribute(w!("width"));
            let _ = root.RemoveAttribute(w!("height"));
            let gap = (side - ICON) / 2.0;
            target.SetTransform(&Matrix3x2::translation(left + gap, top + gap));
            svg.DrawSvgDocument(&drawing);
            target.SetTransform(&Matrix3x2::identity());
        }
        Ok(())
    }
}
