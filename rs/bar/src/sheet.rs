//! Where every window of this library is drawn: with Direct2D in memory, and from there to a window that lets what is behind be
//! seen. With the processor: they are small, and the library of the graphics card takes a lot of memory.

use windows::Win32::Foundation::{COLORREF, D2DERR_RECREATE_TARGET, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
use windows::core::{PCWSTR, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

pub struct Sheet {
    pub factory: ID2D1Factory,
    /// The ends of the lines are round.
    pub round: ID2D1StrokeStyle,
    target: Option<ID2D1DCRenderTarget>,
}

pub fn colour(rgb: u32, a: f32) -> D2D1_COLOR_F {
    let part = |shift: u32| ((rgb >> shift) & 0xff) as f32 / 255.0;
    D2D1_COLOR_F { r: part(16), g: part(8), b: part(0), a }
}

pub fn rounded(left: f32, top: f32, right: f32, bottom: f32, radius: f32) -> D2D1_ROUNDED_RECT {
    let rect = D2D_RECT_F { left, top, right, bottom };
    D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius }
}

pub fn brush(on: &ID2D1RenderTarget, rgb: u32, a: f32) -> Result<ID2D1SolidColorBrush> {
    // SAFETY: the colour lives through the call.
    unsafe { on.CreateSolidColorBrush(&colour(rgb, a), None) }
}

pub fn letters(font: PCWSTR, size: f32) -> Result<IDWriteTextFormat> {
    // SAFETY: the texts are fixed.
    unsafe {
        let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let letters = write.CreateTextFormat(
            font,
            None,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("en"),
        )?;
        letters.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        letters.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        Ok(letters)
    }
}

/// How wide a text is, in points.
pub fn wide(text: &str, letters: &IDWriteTextFormat) -> Result<f32> {
    let text: Vec<u16> = text.encode_utf16().collect();
    let mut about = DWRITE_TEXT_METRICS::default();
    // SAFETY: the text and the place live through the calls.
    unsafe {
        let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        write.CreateTextLayout(&text, letters, 2000.0, 100.0)?.GetMetrics(&mut about)?;
    }
    Ok(about.widthIncludingTrailingWhitespace)
}

impl Sheet {
    pub fn new() -> Result<Self> {
        // SAFETY: the structures live through the calls.
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let round = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                ..Default::default()
            };
            let round = factory.CreateStrokeStyle(&round, None)?;
            Ok(Self { factory, round, target: None })
        }
    }

    /// A part of a circle, from one angle to another: 0 is at the top, and they grow as a clock goes.
    pub fn arc(
        &self,
        at: (f32, f32),
        radius: f32,
        from: f32,
        to: f32,
    ) -> Result<ID2D1PathGeometry> {
        let point =
            |angle: f32| Vector2 { x: at.0 + radius * angle.sin(), y: at.1 - radius * angle.cos() };
        // SAFETY: the structure lives through the call.
        unsafe {
            let arc = self.factory.CreatePathGeometry()?;
            let pen = arc.Open()?;
            pen.BeginFigure(point(from), D2D1_FIGURE_BEGIN_HOLLOW);
            pen.AddArc(&D2D1_ARC_SEGMENT {
                point: point(to),
                size: D2D_SIZE_F { width: radius, height: radius },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if to - from > std::f32::consts::PI {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            pen.EndFigure(D2D1_FIGURE_END_OPEN);
            pen.Close()?;
            Ok(arc)
        }
    }

    /// `size`: in pixels. `all`: how much of it is seen, from 0 to 1. The window stays where it is.
    pub fn show(
        &mut self,
        window: HWND,
        size: (i32, i32),
        dpi: u32,
        all: f32,
        strokes: impl FnOnce(&Self, &ID2D1DCRenderTarget) -> Result<()>,
    ) -> Result<()> {
        self.draw(size, dpi, strokes, |place, _| {
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                SourceConstantAlpha: (all.clamp(0.0, 1.0) * 255.0).round() as u8,
                AlphaFormat: AC_SRC_ALPHA as u8,
                ..Default::default()
            };
            let (size, from) = (SIZE { cx: size.0, cy: size.1 }, POINT::default());
            // SAFETY: the structures live through the call.
            unsafe {
                UpdateLayeredWindow(
                    window,
                    None,
                    None,
                    Some(&size),
                    Some(place),
                    Some(&from),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                )
            }
        })
    }

    /// The same without a window: blue, green, red and how much of each point is there, already multiplied.
    pub fn pixels(
        &mut self,
        size: (i32, i32),
        dpi: u32,
        strokes: impl FnOnce(&Self, &ID2D1DCRenderTarget) -> Result<()>,
    ) -> Result<Vec<u8>> {
        self.draw(size, dpi, strokes, |_, bits| Ok(bits.to_vec()))
    }

    fn draw<T>(
        &mut self,
        (width, height): (i32, i32),
        dpi: u32,
        strokes: impl FnOnce(&Self, &ID2D1DCRenderTarget) -> Result<()>,
        then: impl FnOnce(HDC, &[u8]) -> Result<T>,
    ) -> Result<T> {
        let target = match &self.target {
            Some(target) => target.clone(),
            None => {
                let about = D2D1_RENDER_TARGET_PROPERTIES {
                    r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    ..Default::default()
                };
                // SAFETY: the structure lives through the call.
                let target = unsafe { self.factory.CreateDCRenderTarget(&about) }?;
                self.target.insert(target).clone()
            }
        };
        // SAFETY: each thing of the screen that is asked here is given back at the end, after its last use.
        let done = unsafe {
            let about = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    // from the top to the bottom
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let place = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let done = CreateDIBSection(Some(place), &about, DIB_RGB_COLORS, &mut bits, None, 0)
                .and_then(|picture| {
                    let old = SelectObject(place, picture.into());
                    let all = RECT { left: 0, top: 0, right: width, bottom: height };
                    let done = target.BindDC(place, &all).and_then(|()| {
                        target.SetDpi(dpi as f32, dpi as f32);
                        target.BeginDraw();
                        target.SetTransform(&Matrix3x2::identity());
                        target.Clear(Some(&colour(0, 0.0)));
                        let drawn = strokes(self, &target);
                        target.EndDraw(None, None)?;
                        drawn?;
                        let _ = GdiFlush();
                        let length = width as usize * height as usize * 4;
                        then(place, std::slice::from_raw_parts(bits.cast(), length))
                    });
                    SelectObject(place, old);
                    let _ = DeleteObject(picture.into());
                    done
                });
            let _ = DeleteDC(place);
            done
        };
        if done.as_ref().is_err_and(|e| e.code() == D2DERR_RECREATE_TARGET) {
            self.target = None;
        }
        done
    }
}
