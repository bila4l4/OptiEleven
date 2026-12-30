//! The meter that stays over a game: images of each second, graphics card, processor and memory. A plain window of Windows on top
//! of the rest, that takes no clicks and never the keyboard. It is not inside of the game and does not touch it.

use std::collections::VecDeque;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Result, w};
use windows_numerics::Vector2;

use crate::screen;
use crate::sheet::{Sheet, brush, letters, rounded};

/// In points.
const HEIGHT: f32 = 46.0;
const EDGE: f32 = 14.0;
/// From the edge of the screen.
const AWAY: f32 = 14.0;
const FPS: f32 = 46.0;
const LINE: f32 = 54.0;
const CELL: f32 = 50.0;
const GAP: f32 = 13.0;
/// How many readings the line has.
const MOST: usize = 30;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

/// `None`: it is not known, and a line is shown in its place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// `None`: nobody measures them, and they take no room.
    pub fps: Option<Option<f64>>,
    /// These four in percent, but the heat.
    pub graphics: Option<f64>,
    pub heat: Option<u32>,
    pub processor: Option<f64>,
    pub memory: Option<f64>,
}

struct Paint {
    sheet: Sheet,
    large: IDWriteTextFormat,
    number: IDWriteTextFormat,
    name: IDWriteTextFormat,
}

/// It goes away when it is dropped.
pub struct Meter {
    window: HWND,
    paint: Paint,
    corner: Corner,
    line: VecDeque<f64>,
}

impl Drop for Meter {
    fn drop(&mut self) {
        // SAFETY: it is of this thread, and nobody uses it after this. If it was closed already, it only fails.
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

unsafe extern "system" fn heard(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_DESTROY {
        // SAFETY: no pointers.
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    // SAFETY: what Windows gave, as it came.
    unsafe { DefWindowProcW(window, message, w, l) }
}

impl Meter {
    /// `title`: how the other programs find it. When it is closed, its thread hears `WM_QUIT`.
    pub fn open(title: &str, corner: Corner) -> Result<Self> {
        let paint = Paint::new()?;
        let class = w!("OptiElevenMeter");
        // SAFETY: the texts live through the calls, and the window goes when the meter is dropped.
        let window = unsafe {
            let program: HINSTANCE = GetModuleHandleW(None)?.into();
            // the second time it is there already
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(heard),
                hInstance: program,
                lpszClassName: class,
                ..Default::default()
            });
            let style = WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_TOPMOST
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE;
            let title = HSTRING::from(title);
            CreateWindowExW(
                style,
                class,
                &title,
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(program),
                None,
            )?
        };
        Ok(Self { window, paint, corner, line: VecDeque::new() })
    }

    pub fn go(&mut self, corner: Corner) {
        self.corner = corner;
    }

    /// Each second: it is drawn again, in its corner and on top of the rest.
    pub fn tell(&mut self, now: &Reading) -> Result<()> {
        remember(&mut self.line, now);
        // the main screen is the one that has this point
        let (area, dpi) = screen(POINT::default());
        let size = size(now, dpi);
        let away = (AWAY * dpi as f32 / 96.0).round() as i32;
        let (left, top) = (area.left + away, area.top + away);
        let (right, bottom) = (area.right - away - size.0, area.bottom - away - size.1);
        let (x, y) = match self.corner {
            Corner::TopLeft => (left, top),
            Corner::TopRight => (right, top),
            Corner::BottomLeft => (left, bottom),
            Corner::BottomRight => (right, bottom),
        };
        let Paint { sheet, large, number, name } = &mut self.paint;
        let texts = [&*large, &*number, &*name];
        sheet.show(self.window, size, dpi, 1.0, |sheet, on| {
            strokes(sheet, on, texts, now, &self.line)
        })?;
        // a game that also asks to be on top would hide it
        let flags = SWP_NOACTIVATE | SWP_NOSIZE | SWP_SHOWWINDOW;
        // SAFETY: the window is of this thread.
        unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), x, y, 0, 0, flags) }
    }
}

fn remember(line: &mut VecDeque<f64>, now: &Reading) {
    match now.fps {
        Some(Some(fps)) => {
            line.push_back(fps);
            if line.len() > MOST {
                line.pop_front();
            }
        }
        // another program is in front: its line would not be of the game
        _ => line.clear(),
    }
}

impl Paint {
    fn new() -> Result<Self> {
        Ok(Self {
            sheet: Sheet::new()?,
            large: letters(w!("Segoe UI Variable Display"), 25.0)?,
            number: letters(w!("Segoe UI Variable Text"), 14.0)?,
            name: letters(w!("Segoe UI Variable Text"), 9.5)?,
        })
    }
}

fn width(now: &Reading) -> f32 {
    let fps = if now.fps.is_some() { FPS + LINE + 2.0 * GAP } else { 0.0 };
    2.0 * EDGE + fps + 3.0 * CELL + 2.0 * GAP
}

fn size(now: &Reading, dpi: u32) -> (i32, i32) {
    let whole = |points: f32| (points * dpi as f32 / 96.0).round() as i32;
    (whole(width(now)), whole(HEIGHT))
}

fn strokes(
    sheet: &Sheet,
    on: &ID2D1DCRenderTarget,
    [large, number, name]: [&IDWriteTextFormat; 3],
    now: &Reading,
    line: &VecDeque<f64>,
) -> Result<()> {
    const TEAL: u32 = 0x55cdbf;
    let shown = |percent: Option<f64>| match percent {
        Some(percent) => format!("{percent:.0} %"),
        None => "–".into(),
    };
    let tone = |percent: Option<f64>, much: f64| match percent {
        Some(percent) if percent >= much => 0xffa65c,
        _ => TEAL,
    };
    // SAFETY: the target has where to draw, and everything lives until its end.
    unsafe {
        let write = |text: &str, letters, (x, top, wide, high): (f32, f32, f32, f32), rgb, a| {
            let place = D2D_RECT_F { left: x, top, right: x + wide, bottom: top + high };
            on.DrawText(
                &HSTRING::from(text),
                letters,
                &place,
                &brush(on, rgb, a)?,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
            Ok::<_, windows::core::Error>(())
        };
        let card = rounded(0.5, 0.5, width(now) - 0.5, HEIGHT - 0.5, 12.0);
        on.FillRoundedRectangle(&card, &brush(on, 0x121716, 0.84)?);
        on.DrawRoundedRectangle(&card, &brush(on, 0xffffff, 0.12)?, 1.0, None);
        let mut x = EDGE;
        if let Some(fps) = now.fps {
            let text = fps.map_or_else(|| "–".into(), |fps| format!("{fps:.0}"));
            write(&text, large, (x, 3.0, FPS + 8.0, 28.0), 0xffffff, 1.0)?;
            write("FPS", name, (x, 29.0, FPS, 12.0), TEAL, 1.0)?;
            x += FPS + GAP;
            trace(sheet, on, (x, 11.0, LINE, 24.0), line, TEAL)?;
            x += LINE + GAP;
        }
        let heat = now.heat.map(|heat| format!("{heat}°")).unwrap_or_default();
        let cells = [
            ("GPU", now.graphics, heat, 101.0),
            ("CPU", now.processor, String::new(), 90.0),
            ("RAM", now.memory, String::new(), 85.0),
        ];
        for (at, (what, percent, more, much)) in cells.into_iter().enumerate() {
            if at > 0 || now.fps.is_some() {
                let (from, to) =
                    (Vector2 { x: x - GAP / 2.0, y: 12.0 }, Vector2 { x: x - GAP / 2.0, y: 34.0 });
                on.DrawLine(from, to, &brush(on, 0xffffff, 0.12)?, 1.0, None);
            }
            write(what, name, (x, 6.0, CELL, 12.0), 0xffffff, 0.62)?;
            if !more.is_empty() {
                write(&more, name, (x + 27.0, 6.0, CELL, 12.0), 0xffffff, 0.86)?;
            }
            write(&shown(percent), number, (x, 17.0, CELL + 6.0, 18.0), 0xffffff, 1.0)?;
            let bar = |part: f32| rounded(x, 37.0, x + (CELL - 6.0) * part, 39.5, 1.25);
            on.FillRoundedRectangle(&bar(1.0), &brush(on, 0xffffff, 0.14)?);
            let part = (percent.unwrap_or(0.0) / 100.0).clamp(0.0, 1.0) as f32;
            if part > 0.02 {
                on.FillRoundedRectangle(&bar(part), &brush(on, tone(percent, much), 1.0)?);
            }
            x += CELL + GAP;
        }
        Ok(())
    }
}

/// The last half a minute, from nothing to a little more than the highest one.
unsafe fn trace(
    sheet: &Sheet,
    on: &ID2D1DCRenderTarget,
    (left, top, wide, high): (f32, f32, f32, f32),
    line: &VecDeque<f64>,
    tone: u32,
) -> Result<()> {
    let most = line.iter().copied().fold(1.0, f64::max) * 1.1;
    // the newest one is always at the end
    let first = MOST - line.len();
    let point = |(at, fps): (usize, &f64)| Vector2 {
        x: left + wide * (first + at) as f32 / (MOST - 1) as f32,
        y: top + high * (1.0 - (fps / most) as f32),
    };
    let points: Vec<_> = line.iter().enumerate().map(point).collect();
    // SAFETY: as in `strokes`.
    unsafe {
        let (from, to) =
            (Vector2 { x: left, y: top + high }, Vector2 { x: left + wide, y: top + high });
        on.DrawLine(from, to, &brush(on, 0xffffff, 0.14)?, 1.0, None);
        let [start, rest @ ..] = points.as_slice() else { return Ok(()) };
        let Some(end) = rest.last() else { return Ok(()) };
        for (style, closed) in [(D2D1_FIGURE_BEGIN_FILLED, true), (D2D1_FIGURE_BEGIN_HOLLOW, false)]
        {
            let shape = sheet.factory.CreatePathGeometry()?;
            let pen = shape.Open()?;
            pen.BeginFigure(if closed { Vector2 { x: start.x, y: from.y } } else { *start }, style);
            if closed {
                pen.AddLine(*start);
            }
            pen.AddLines(rest);
            if closed {
                pen.AddLine(Vector2 { x: end.x, y: from.y });
            }
            pen.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
            pen.Close()?;
            if closed {
                on.FillGeometry(&shape, &brush(on, tone, 0.18)?, None);
            } else {
                on.DrawGeometry(&shape, &brush(on, tone, 1.0)?, 1.5, &sheet.round);
            }
        }
    }
    Ok(())
}

/// What it looks like after those readings, without a window, as `moment::picture`.
pub fn picture(all: &[Reading], dpi: u32) -> Result<((i32, i32), Vec<u8>)> {
    let now = all.last().copied().unwrap_or_default();
    let mut line = VecDeque::new();
    all.iter().for_each(|one| remember(&mut line, one));
    let Paint { mut sheet, large, number, name } = Paint::new()?;
    let size = size(&now, dpi);
    let pixels = sheet
        .pixels(size, dpi, |sheet, on| strokes(sheet, on, [&large, &number, &name], &now, &line))?;
    Ok((size, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_images_take_room_only_when_somebody_measures_them() {
        let without = Reading::default();
        let with = Reading { fps: Some(None), ..without };
        let wide = |now: &Reading| picture(&[*now], 96).unwrap().0.0;
        assert!(wide(&with) > wide(&without) + 100);
        // not known yet is not another size: the meter does not jump
        let known =
            Reading { fps: Some(Some(1234.0)), graphics: Some(100.0), heat: Some(104), ..with };
        assert_eq!(wide(&known), wide(&with));
    }

    #[test]
    fn the_line_is_of_one_game() {
        let mut line = VecDeque::new();
        let of = |fps| Reading { fps: Some(fps), ..Reading::default() };
        (0..40).for_each(|_| remember(&mut line, &of(Some(60.0))));
        assert_eq!(line.len(), MOST);
        remember(&mut line, &of(None));
        assert!(line.is_empty());
    }
}
