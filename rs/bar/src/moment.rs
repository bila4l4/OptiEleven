//! What is seen when memory was freed: our logo comes in, opens and counts how much, and goes. It is a window that takes no
//! clicks and never the keyboard, in a thread of its own that ends with it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::sheet::{Sheet, brush, colour, letters, rounded, wide};
use crate::{is_light, mouse, screen};

/// All of it, in points: also what goes out of the pill for a moment.
const HEIGHT: f32 = 156.0;
const AROUND: f32 = 44.0;
/// The pill, that begins as a circle.
const PILL: f32 = 76.0;
/// From its bottom to the taskbar.
const OVER: f32 = 28.0;
/// From the logo to the texts, and from them to the end.
const GAPS: (f32, f32) = (4.0, 30.0);
/// How long it is there, in milliseconds.
pub const LONG: f32 = 2400.0;

pub struct Moment {
    /// The number when that part of it was counted, from 0 to 1.
    pub number: Box<dyn Fn(f32) -> String + Send>,
    /// What the number is.
    pub label: String,
    pub right_to_left: bool,
    /// `None`: as the taskbar.
    pub light: Option<bool>,
    /// Without movement, even if Windows has it.
    pub still: bool,
}

/// Where each thing is at one time. All of it goes from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    /// How much of the window is seen.
    all: f32,
    /// From below to its place.
    up: f32,
    size: f32,
    /// From a circle to the whole pill.
    open: f32,
    /// Each line of the 11 of the logo.
    lines: [f32; 2],
    texts: f32,
    count: f32,
    /// When the number is whole: a wave, and a light that goes over the pill.
    wave: f32,
}

impl Frame {
    const STILL: Self = Self {
        all: 1.0,
        up: 1.0,
        size: 1.0,
        open: 1.0,
        lines: [1.0; 2],
        texts: 1.0,
        count: 1.0,
        wave: 1.0,
    };

    /// `at`: in milliseconds.
    fn at(at: f32) -> Self {
        let part = |from: f32, to: f32| ((at - from) / (to - from)).clamp(0.0, 1.0);
        let slow = |t: f32, power: i32| 1.0 - (1.0 - t).powi(power);
        // goes a little too far, and comes back
        let spring = |t: f32| 1.0 + 2.4 * (t - 1.0).powi(3) + 1.4 * (t - 1.0).powi(2);
        let leave = part(2030.0, LONG).powi(3);
        Self {
            all: part(0.0, 150.0) * (1.0 - leave),
            up: slow(part(0.0, 480.0), 4) - 0.5 * leave,
            size: (0.45 + 0.55 * spring(part(0.0, 440.0))) * (1.0 - 0.06 * leave),
            open: slow(part(300.0, 820.0), 5) - 0.12 * leave,
            lines: [slow(part(120.0, 420.0), 3), slow(part(210.0, 510.0), 3)],
            texts: slow(part(430.0, 760.0), 3),
            count: slow(part(420.0, 1280.0), 3),
            wave: part(1180.0, 1850.0),
        }
    }
}

/// The colours, in light and in dark.
struct Tones {
    top: u32,
    bottom: u32,
    edge: (u32, f32),
    ink: u32,
    teal: u32,
    shadow: f32,
    shine: f32,
}

const DARK: Tones = Tones {
    top: 0x2a302e,
    bottom: 0x191d1c,
    edge: (0xffffff, 0.13),
    ink: 0xf4f7f6,
    teal: 0x55cdbf,
    shadow: 0.030,
    shine: 0.13,
};
const LIGHT: Tones = Tones {
    top: 0xffffff,
    bottom: 0xf3f7f6,
    edge: (0x0b2e2a, 0.12),
    ink: 0x1a1c1c,
    teal: 0x0d7a72,
    shadow: 0.010,
    shine: 0.0,
};

struct Look<'a> {
    what: &'a Moment,
    tones: &'static Tones,
    number: IDWriteTextFormat,
    label: IDWriteTextFormat,
    /// Of the whole pill.
    width: f32,
}

impl<'a> Look<'a> {
    fn new(what: &'a Moment) -> Result<Self> {
        let number = letters(w!("Segoe UI Variable Display"), 27.0)?;
        let label = letters(w!("Segoe UI Variable Text"), 12.5)?;
        if what.right_to_left {
            for letters in [&number, &label] {
                // SAFETY: no pointers.
                unsafe { letters.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)? };
            }
        }
        let texts = wide(&(what.number)(1.0), &number)?.max(wide(&what.label, &label)?);
        let width = PILL + GAPS.0 + texts.ceil() + GAPS.1;
        let tones = if what.light.unwrap_or_else(is_light) { &LIGHT } else { &DARK };
        Ok(Self { what, tones, number, label, width })
    }

    /// Of the window, in pixels.
    fn size(&self, dpi: u32) -> (i32, i32) {
        let whole = |points: f32| (points * dpi as f32 / 96.0).round() as i32;
        (whole(self.width + 2.0 * AROUND), whole(HEIGHT))
    }

    fn strokes(&self, sheet: &Sheet, on: &ID2D1DCRenderTarget, now: Frame) -> Result<()> {
        let Tones { edge, ink, teal, .. } = *self.tones;
        let middle = Vector2 { x: self.width / 2.0 + AROUND, y: HEIGHT / 2.0 };
        let width = PILL + (self.width - PILL) * now.open;
        let (left, right) = (middle.x - width / 2.0, middle.x + width / 2.0);
        let (top, bottom) = (middle.y - PILL / 2.0, middle.y + PILL / 2.0);
        let to_left = self.what.right_to_left;
        let logo = Vector2 {
            x: if to_left { right - PILL / 2.0 } else { left + PILL / 2.0 },
            y: middle.y,
        };
        let moved = Matrix3x2::scale_around(now.size, now.size, middle)
            * Matrix3x2::translation(0.0, 26.0 * (1.0 - now.up));
        // SAFETY: the target has where to draw, and everything lives until its end.
        unsafe {
            on.SetTransform(&moved);
            for step in 1..=12 {
                let far = step as f32 * 1.5;
                let soft = rounded(
                    left - far,
                    top - far + 5.0,
                    right + far,
                    bottom + far + 5.0,
                    PILL / 2.0 + far,
                );
                on.FillRoundedRectangle(&soft, &brush(on, 0, self.tones.shadow)?);
            }
            self.wave(on, logo, now.wave)?;

            let pill = rounded(left, top, right, bottom, PILL / 2.0);
            let (above, below) = (Vector2 { x: 0.0, y: top }, Vector2 { x: 0.0, y: bottom });
            let tones = [(0.0, self.tones.top, 0.985), (1.0, self.tones.bottom, 0.985)];
            on.FillRoundedRectangle(&pill, &along(on, above, below, &tones)?);
            // a little of our colour comes from the logo
            let glow = [(0.0, teal, 0.20), (1.0, teal, 0.0)];
            on.FillRoundedRectangle(&pill, &around(on, logo, 74.0, &glow)?);
            if now.wave > 0.0 && now.wave < 1.0 && self.tones.shine > 0.0 {
                let at = left - 60.0 + (width + 120.0) * now.wave;
                let (from, to) =
                    (Vector2 { x: at - 46.0, y: top }, Vector2 { x: at + 46.0, y: top + 26.0 });
                let light =
                    [(0.0, 0xffffff, 0.0), (0.5, 0xffffff, self.tones.shine), (1.0, 0xffffff, 0.0)];
                on.FillRoundedRectangle(&pill, &along(on, from, to, &light)?);
            }
            let inside =
                rounded(left + 0.5, top + 0.5, right - 0.5, bottom - 0.5, PILL / 2.0 - 0.5);
            on.DrawRoundedRectangle(&inside, &brush(on, edge.0, edge.1)?, 1.0, None);

            self.logo(sheet, on, logo, now, &moved)?;

            // the texts, that never go out of the pill
            on.SetTransform(&moved);
            if now.texts > 0.0 {
                let slide = 12.0 * (1.0 - now.texts) * if to_left { 1.0 } else { -1.0 };
                let (from, to) = if to_left {
                    (left + 14.0, right - PILL + 8.0)
                } else {
                    (left + PILL - 8.0, right - 14.0)
                };
                let aside = 8.0 + GAPS.0;
                let aside = if to_left { (0.0, aside) } else { (aside, 0.0) };
                let clip = D2D_RECT_F { left: from, top, right: to, bottom };
                on.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                let line = |from_top: f32, height: f32| D2D_RECT_F {
                    left: from + aside.0 + slide,
                    top: top + from_top,
                    right: to - aside.1 + slide,
                    bottom: top + from_top + height,
                };
                let write = |text: String, letters: &IDWriteTextFormat, place, a: f32| {
                    on.DrawText(
                        &HSTRING::from(text),
                        letters,
                        &place,
                        &brush(on, ink, a * now.texts)?,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                    Ok::<_, windows::core::Error>(())
                };
                let done =
                    write((self.what.number)(now.count), &self.number, line(10.0, 34.0), 1.0)
                        .and_then(|()| {
                            write(self.what.label.clone(), &self.label, line(44.0, 18.0), 0.68)
                        });
                on.PopAxisAlignedClip();
                done?;
            }
            Ok(())
        }
    }

    /// The ring of the logo is drawn as the number grows, and its 11 comes from below.
    fn logo(
        &self,
        sheet: &Sheet,
        on: &ID2D1DCRenderTarget,
        at: Vector2,
        now: Frame,
        moved: &Matrix3x2,
    ) -> Result<()> {
        use std::f32::consts::FRAC_PI_4;
        const SCALE: f32 = 0.72;
        const THICK: f32 = 6.5;
        let Tones { ink, teal, .. } = *self.tones;
        // the same numbers as docs/logo.svg, that is of 64 x 64
        let (middle, radius, from, whole) = ((32.0, 34.0), 22.0, FRAC_PI_4, 6.0 * FRAC_PI_4);
        let place = Matrix3x2::translation(-32.0, -32.0)
            * Matrix3x2::scale(SCALE, SCALE)
            * Matrix3x2::translation(at.x, at.y);
        // SAFETY: as in `strokes`.
        unsafe {
            on.SetTransform(&(place * *moved));
            let track = sheet.arc(middle, radius, from, from + whole)?;
            on.DrawGeometry(&track, &brush(on, ink, 0.14)?, THICK, &sheet.round);
            if now.count > 0.0 {
                let ring = sheet.arc(middle, radius, from, from + whole * now.count.max(0.01))?;
                on.DrawGeometry(&ring, &brush(on, ink, 1.0)?, THICK, &sheet.round);
            }
            for (x, up) in [23.5, 36.5].into_iter().zip(now.lines) {
                if up == 0.0 {
                    continue;
                }
                let down = 14.0 * (1.0 - up);
                let one = sheet.factory.CreatePathGeometry()?;
                let pen = one.Open()?;
                pen.BeginFigure(Vector2 { x, y: 12.5 + down }, D2D1_FIGURE_BEGIN_HOLLOW);
                pen.AddLine(Vector2 { x: x + 4.0, y: 8.5 + down });
                pen.AddLine(Vector2 { x: x + 4.0, y: 31.0 + down });
                pen.EndFigure(D2D1_FIGURE_END_OPEN);
                pen.Close()?;
                on.DrawGeometry(&one, &brush(on, teal, up)?, THICK, &sheet.round);
            }
        }
        Ok(())
    }

    /// A ring that grows from the logo and some sparks, behind the pill.
    fn wave(&self, on: &ID2D1DCRenderTarget, at: Vector2, wave: f32) -> Result<()> {
        if wave <= 0.0 || wave >= 1.0 {
            return Ok(());
        }
        let far = 1.0 - (1.0 - wave).powi(3);
        let left = (1.0 - wave).powi(2);
        let circle =
            |point: Vector2, radius: f32| D2D1_ELLIPSE { point, radiusX: radius, radiusY: radius };
        // SAFETY: as in `strokes`.
        unsafe {
            let ring = circle(at, PILL / 2.0 + 26.0 * far);
            on.DrawEllipse(&ring, &brush(on, self.tones.teal, 0.55 * left)?, 2.0, None);
            for spark in 0..12 {
                let angle = (spark as f32 * 30.0 + 12.0).to_radians();
                // not all of them as far, or it would be another ring
                let far = PILL / 2.0 + [30.0, 20.0, 25.0][spark % 3] * far;
                let point = Vector2 { x: at.x + far * angle.sin(), y: at.y - far * angle.cos() };
                let radius = [2.6, 1.8, 2.2][spark % 3] * (0.4 + 0.6 * left);
                on.FillEllipse(&circle(point, radius), &brush(on, self.tones.teal, left.sqrt())?);
            }
        }
        Ok(())
    }
}

/// Colours with their place, from 0 to 1, and how much of each.
type Stops = [(f32, u32, f32)];

fn stops(on: &ID2D1RenderTarget, stops: &Stops) -> Result<ID2D1GradientStopCollection> {
    let stops: Vec<_> = stops
        .iter()
        .map(|(position, rgb, a)| D2D1_GRADIENT_STOP {
            position: *position,
            color: colour(*rgb, *a),
        })
        .collect();
    // SAFETY: the list lives through the call.
    unsafe { on.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) }
}

fn along(
    on: &ID2D1RenderTarget,
    from: Vector2,
    to: Vector2,
    tones: &Stops,
) -> Result<ID2D1LinearGradientBrush> {
    let about = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: from, endPoint: to };
    // SAFETY: the structure lives through the call.
    unsafe { on.CreateLinearGradientBrush(&about, None, &stops(on, tones)?) }
}

fn around(
    on: &ID2D1RenderTarget,
    center: Vector2,
    radius: f32,
    tones: &Stops,
) -> Result<ID2D1RadialGradientBrush> {
    let about = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
        center,
        radiusX: radius,
        radiusY: radius,
        ..Default::default()
    };
    // SAFETY: the structure lives through the call.
    unsafe { on.CreateRadialGradientBrush(&about, None, &stops(on, tones)?) }
}

/// Whether Windows moves its own things: Settings > Accessibility > Visual effects.
fn moves() -> bool {
    let mut on = BOOL::from(true);
    let flags = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
    let place = Some((&raw mut on).cast());
    // SAFETY: the place has the size that Windows writes, and lives through the call.
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, place, flags) };
    on.as_bool()
}

/// Shows it, and does not wait for its end. If there is one already, that one goes on alone.
pub fn show(what: Moment) {
    static ON: AtomicBool = AtomicBool::new(false);
    if ON.swap(true, Ordering::AcqRel) {
        return;
    }
    let started = std::thread::Builder::new().spawn(move || {
        // it only says what was done already: if Windows cannot draw it, nothing is lost
        let _ = run(&what);
        ON.store(false, Ordering::Release);
    });
    // there was no memory for it
    if started.is_err() {
        ON.store(false, Ordering::Release);
    }
}

unsafe extern "system" fn heard(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: what Windows gave, as it came.
    unsafe { DefWindowProcW(window, message, w, l) }
}

fn run(what: &Moment) -> Result<()> {
    let look = Look::new(what)?;
    let mut sheet = Sheet::new()?;
    let (area, dpi) = screen(mouse());
    let size = look.size(dpi);
    let whole = |points: f32| (points * dpi as f32 / 96.0).round() as i32;
    let x = (area.left + area.right - size.0) / 2;
    let y = area.bottom - whole(OVER) - (size.1 + whole(PILL)) / 2;
    let class = w!("OptiElevenMoment");
    // SAFETY: the texts live through the calls, and the window is of this thread, that ends it.
    unsafe {
        let program: HINSTANCE = GetModuleHandleW(None)?.into();
        // the second time it is there already
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(heard),
            hInstance: program,
            lpszClassName: class,
            ..Default::default()
        });
        let style =
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let window = CreateWindowExW(
            style,
            class,
            w!("OptiEleven Moment"),
            WS_POPUP,
            x,
            y,
            size.0,
            size.1,
            None,
            None,
            Some(program),
            None,
        )?;
        let is_still = what.still || !moves();
        let start = Instant::now();
        let mut done = Ok(());
        let mut is_first = true;
        loop {
            let at = start.elapsed().as_secs_f32() * 1000.0;
            if at >= LONG || done.is_err() {
                break;
            }
            if is_first || !is_still {
                let now = if is_still { Frame::STILL } else { Frame::at(at) };
                done = sheet
                    .show(window, size, dpi, now.all, |sheet, on| look.strokes(sheet, on, now));
            }
            if std::mem::take(&mut is_first) {
                let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            }
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
            // the next time that the screen changes
            if is_still || DwmFlush().is_err() {
                std::thread::sleep(Duration::from_millis(16));
            }
        }
        let _ = DestroyWindow(window);
        done
    }
}

/// What it looks like at that time, without a window: blue, green, red and how much of each point, already multiplied. For the
/// tests, and to take its pictures.
pub fn picture(what: &Moment, at: f32, dpi: u32) -> Result<((i32, i32), Vec<u8>)> {
    let look = Look::new(what)?;
    let size = look.size(dpi);
    let now = if what.still { Frame::STILL } else { Frame::at(at) };
    let mut pixels = Sheet::new()?.pixels(size, dpi, |sheet, on| look.strokes(sheet, on, now))?;
    for part in &mut pixels {
        *part = (f32::from(*part) * now.all).round() as u8;
    }
    Ok((size, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(right_to_left: bool) -> Moment {
        Moment {
            number: Box::new(|part| format!("{:.1} GB", 1.6 * part)),
            label: "de memoria libre".into(),
            right_to_left,
            light: Some(false),
            still: false,
        }
    }

    #[test]
    fn it_starts_and_ends_with_nothing_and_stays_whole_in_the_middle() {
        assert_eq!(Frame::at(0.0).all, 0.0);
        assert_eq!(Frame::at(LONG).all, 0.0);
        let whole = Frame::at(1900.0);
        assert_eq!(whole, Frame::STILL);
        // time to read the number
        assert_eq!(Frame::at(1290.0).count, 1.0);
        assert_eq!(Frame::at(2030.0).all, 1.0);
    }

    #[test]
    fn the_number_never_goes_back() {
        let counts: Vec<_> = (0..=240).map(|step| Frame::at(step as f32 * 10.0).count).collect();
        assert!(counts.is_sorted());
    }

    #[test]
    fn nothing_is_cut_at_the_edges() {
        for right_to_left in [false, true] {
            for step in 0..=48 {
                let ((width, height), pixels) =
                    picture(&moment(right_to_left), step as f32 * 50.0, 96).unwrap();
                let there = |x: i32, y: i32| pixels[((y * width + x) * 4 + 3) as usize];
                let sides = (0..height).flat_map(|y| [there(0, y), there(width - 1, y)]);
                let ends = (0..width).flat_map(|x| [there(x, 0), there(x, height - 1)]);
                assert_eq!(sides.chain(ends).max(), Some(0), "{step}");
            }
        }
    }
}
