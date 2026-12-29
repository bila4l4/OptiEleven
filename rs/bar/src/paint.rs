//! How the bar looks.

use windows::Win32::Foundation::{COLORREF, D2DERR_RECREATE_TARGET, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
use windows::core::{HSTRING, Interface, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::place::{BUTTONS, Button, HEIGHT, WIDTH, spot};

const ICON: f32 = 28.0;

fn picture(button: Button) -> &'static [u8] {
    match button {
        Button::Free => include_bytes!("../../app/assets/icons/memory.svg"),
        Button::Cut => include_bytes!("../../app/assets/icons/scissors.svg"),
        Button::Open => include_bytes!("../../app/assets/icons/rocket.svg"),
    }
}

pub struct Paint {
    factory: ID2D1Factory,
    letters: IDWriteTextFormat,
    round: ID2D1StrokeStyle,
    target: Option<ID2D1DCRenderTarget>,
}

fn colour(rgb: u32, a: f32) -> D2D1_COLOR_F {
    let part = |shift: u32| ((rgb >> shift) & 0xff) as f32 / 255.0;
    D2D1_COLOR_F { r: part(16), g: part(8), b: part(0), a }
}

fn rounded(left: f32, top: f32, right: f32, bottom: f32, radius: f32) -> D2D1_ROUNDED_RECT {
    let rect = D2D_RECT_F { left, top, right, bottom };
    D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius }
}

impl Paint {
    pub fn new() -> Result<Self> {
        // SAFETY: the texts are fixed.
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let letters = write.CreateTextFormat(
                w!("Segoe UI Variable Text"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                11.0,
                w!("en"),
            )?;
            letters.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            letters.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let round = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                ..Default::default()
            };
            let round = factory.CreateStrokeStyle(&round, None)?;
            Ok(Self { factory, letters, round, target: None })
        }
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
        let target = match &self.target {
            Some(target) => target.clone(),
            None => {
                // with the processor: it is small, and the library of the graphics card takes a lot of memory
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
        let (width, height) = size;
        // SAFETY: each thing of the screen that is asked here is given back at the end.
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
                    let done = target
                        .BindDC(place, &all)
                        .and_then(|()| self.strokes(&target, dpi, used, hot))
                        .and_then(|()| {
                            let blend = BLENDFUNCTION {
                                BlendOp: AC_SRC_OVER as u8,
                                SourceConstantAlpha: 255,
                                AlphaFormat: AC_SRC_ALPHA as u8,
                                ..Default::default()
                            };
                            let size = SIZE { cx: width, cy: height };
                            let from = POINT::default();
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

    unsafe fn strokes(
        &self,
        target: &ID2D1DCRenderTarget,
        dpi: u32,
        used: f64,
        hot: Option<Button>,
    ) -> Result<()> {
        // SAFETY: the target has where to draw, and everything lives until its end.
        unsafe {
            let brush = |rgb: u32, a: f32| target.CreateSolidColorBrush(&colour(rgb, a), None);
            target.SetDpi(dpi as f32, dpi as f32);
            target.BeginDraw();
            target.SetTransform(&Matrix3x2::identity());
            target.Clear(Some(&colour(0, 0.0)));
            let card = rounded(0.5, 0.5, WIDTH - 0.5, HEIGHT - 0.5, 14.0);
            target.FillRoundedRectangle(&card, &brush(0x1f2322, 0.96)?);
            target.DrawRoundedRectangle(&card, &brush(0xffffff, 0.14)?, 1.0, None);

            // the memory
            let (x, y, radius) = (WIDTH / 2.0, 30.0, 18.0);
            let ring = D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: radius, radiusY: radius };
            target.DrawEllipse(&ring, &brush(0xffffff, 0.16)?, 4.0, None);
            let used = used.clamp(0.01, 0.999) as f32;
            let tone = if used >= 0.85 { 0xffa65c } else { 0x55cdbf };
            let angle = used * std::f32::consts::TAU;
            let arc = self.factory.CreatePathGeometry()?;
            let pen = arc.Open()?;
            pen.BeginFigure(Vector2 { x, y: y - radius }, D2D1_FIGURE_BEGIN_HOLLOW);
            pen.AddArc(&D2D1_ARC_SEGMENT {
                point: Vector2 { x: x + radius * angle.sin(), y: y - radius * angle.cos() },
                size: D2D_SIZE_F { width: radius, height: radius },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if used > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
            });
            pen.EndFigure(D2D1_FIGURE_END_OPEN);
            pen.Close()?;
            target.DrawGeometry(&arc, &brush(tone, 1.0)?, 4.0, &self.round);
            let text = HSTRING::from(format!("{}", (used * 100.0).round()));
            let place = D2D_RECT_F { left: 0.0, top: y - 12.0, right: WIDTH, bottom: y + 11.0 };
            target.DrawText(
                &text,
                &self.letters,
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
            target.EndDraw(None, None)
        }
    }
}
