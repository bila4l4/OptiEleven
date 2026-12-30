//! The floating bar: the memory in use and three buttons, at the edge of the screen. It is a plain window of Windows, drawn with
//! Direct2D, so that the icon next to the clock stays small. It never takes the keyboard: everything here is in the small
//! window too. And the moment that is seen when memory was freed.

pub mod meter;
pub mod moment;
mod paint;
mod place;
mod sheet;

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Controls::{
    TOOLTIPS_CLASSW, TTF_SUBCLASS, TTM_ADDTOOLW, TTM_SETMAXTIPWIDTH, TTS_ALWAYSTIP, TTS_NOPREFIX,
    TTTOOLINFOW, WM_MOUSELEAVE,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, GetDpiForWindow,
    MDT_EFFECTIVE_DPI, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PWSTR, Result, w};

use paint::Paint;
use place::{Area, HEIGHT, WIDTH, hit, settle, spot};
pub use place::{BUTTONS, Button, Place};

/// What the bar tells to who opened it.
pub enum Said {
    Pressed(Button),
    /// It was dragged there.
    Moved(Place),
}

struct Inner {
    window: HWND,
    paint: Paint,
    say: Box<dyn Fn(Said)>,
    /// From 0 to 1.
    used: f64,
    hot: Option<Button>,
    down: Option<Down>,
}

/// The button of the mouse is down.
struct Down {
    /// From the corner of the bar to the mouse.
    from: (i32, i32),
    start: (i32, i32),
    drags: bool,
}

thread_local! {
    static BAR: RefCell<Option<Inner>> = const { RefCell::new(None) };
}

/// It goes away when it is dropped. Only one in each thread, that has to go through its messages.
pub struct Bar(HWND);

impl Drop for Bar {
    fn drop(&mut self) {
        BAR.with(|bar| bar.replace(None));
        // SAFETY: it is of this thread, and nobody uses it after this.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

impl Bar {
    /// `place`: where it was the last time. `texts`: what each button does, in the order of `BUTTONS`.
    pub fn open(
        place: Option<Place>,
        texts: [String; 3],
        used: f64,
        say: Box<dyn Fn(Said)>,
    ) -> Result<Self> {
        let class = w!("OptiElevenBar");
        // SAFETY: the texts live through the calls, and the window goes when the bar is dropped.
        unsafe {
            let program: HINSTANCE = GetModuleHandleW(None)?.into();
            // the second time it is there already
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(heard),
                hInstance: program,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: class,
                ..Default::default()
            });
            let style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let name = w!("OptiEleven Bar");
            let window = CreateWindowExW(
                style,
                class,
                name,
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(program),
                None,
            )?;
            let bar = Self(window);
            let paint = Paint::new()?;
            let (hot, down) = (None, None);
            BAR.set(Some(Inner { window, paint, say, used, hot, down }));
            let at = place.map_or(POINT::default(), |at| POINT { x: at.x, y: at.y });
            let (area, dpi) = screen(at);
            let size = size(dpi);
            let place = place.unwrap_or_else(|| area.first(size));
            put(window, settle(place, size, area));
            draw();
            hints(window, program, texts, dpi)?;
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            Ok(bar)
        }
    }

    /// `used`: the memory, from 0 to 1.
    pub fn tell(&self, used: f64) {
        let is_new = BAR.with_borrow_mut(|bar| {
            let Some(bar) = bar else { return false };
            let whole = |used: f64| (used * 100.0).round();
            whole(std::mem::replace(&mut bar.used, used)) != whole(used)
        });
        if is_new {
            draw();
        }
    }

    /// While a game or a video has the whole screen.
    pub fn hide(&self, on: bool) {
        // SAFETY: the window is of this thread.
        unsafe {
            if IsWindowVisible(self.0).as_bool() == on {
                let _ = ShowWindow(self.0, if on { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
        }
    }
}

fn size(dpi: u32) -> (i32, i32) {
    let whole = |points: f32| (points * dpi as f32 / 96.0).round() as i32;
    (whole(WIDTH), whole(HEIGHT))
}

/// For a process that has nobody else to say it: without this Windows stretches its windows, and they are blurred on a screen
/// at 150 %. Before the first window.
pub fn sharp() {
    // SAFETY: there are no pointers. If it was said already, nothing changes.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// The part of the screen that the taskbar leaves free, and its points for each inch.
fn screen(at: POINT) -> (Area, u32) {
    let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut dpi, mut same) = (96, 96);
    // SAFETY: the places live through the calls.
    unsafe {
        let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
        let _ = GetMonitorInfoW(monitor, &mut about);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
    }
    let RECT { left, top, right, bottom } = about.rcWork;
    (Area { left, top, right, bottom }, dpi)
}

fn put(window: HWND, place: Place) {
    let flags = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER;
    // SAFETY: the window is of this thread.
    let _ = unsafe { SetWindowPos(window, None, place.x, place.y, 0, 0, flags) };
}

fn draw() {
    BAR.with_borrow_mut(|bar| {
        if let Some(bar) = bar {
            // SAFETY: the window is of this thread.
            let dpi = unsafe { GetDpiForWindow(bar.window) }.max(96);
            // the next one will be right
            let _ = bar.paint.draw(bar.window, size(dpi), dpi, bar.used, bar.hot);
        }
    });
}

/// What each button does, when the mouse stays on it.
fn hints(window: HWND, program: HINSTANCE, texts: [String; 3], dpi: u32) -> Result<()> {
    // SAFETY: the texts live through the calls, that copy them.
    unsafe {
        let style = WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX);
        let hint = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            TOOLTIPS_CLASSW,
            None,
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            Some(window),
            None,
            Some(program),
            None,
        )?;
        let width = LPARAM(320 * dpi as isize / 96);
        SendMessageW(hint, TTM_SETMAXTIPWIDTH, None, Some(width));
        for (place, (button, text)) in BUTTONS.into_iter().zip(texts).enumerate() {
            let mut text: Vec<u16> = HSTRING::from(text).iter().copied().chain([0]).collect();
            let whole = |points: f32| (points * dpi as f32 / 96.0) as i32;
            let (x, y, side) = spot(button);
            let about = TTTOOLINFOW {
                cbSize: size_of::<TTTOOLINFOW>() as u32,
                uFlags: TTF_SUBCLASS,
                hwnd: window,
                uId: place,
                rect: RECT {
                    left: whole(x),
                    top: whole(y),
                    right: whole(x + side),
                    bottom: whole(y + side),
                },
                lpszText: PWSTR(text.as_mut_ptr()),
                ..Default::default()
            };
            let about = LPARAM(&raw const about as isize);
            SendMessageW(hint, TTM_ADDTOOLW, None, Some(about));
        }
    }
    Ok(())
}

/// The colour of the taskbar: what is on the desktop goes with it.
fn is_light() -> bool {
    let mut light = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: the places live through the call, and have the size that it says.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&mut size),
        )
    };
    read.is_ok() && light == 1
}

fn mouse() -> POINT {
    let mut at = POINT::default();
    // SAFETY: the place lives through the call.
    let _ = unsafe { GetCursorPos(&mut at) };
    at
}

unsafe extern "system" fn heard(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let at = (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
    // SAFETY: the window is of this thread, and what Windows sent goes on to Windows.
    unsafe {
        match message {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_MOUSEMOVE => moved(window, at),
            WM_MOUSELEAVE => heat(None),
            WM_LBUTTONDOWN => {
                SetCapture(window);
                let start = mouse();
                BAR.with_borrow_mut(|bar| {
                    if let Some(bar) = bar {
                        bar.down = Some(Down { from: at, start: (start.x, start.y), drags: false });
                    }
                });
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                released(window, at);
            }
            // another window took the mouse
            WM_CAPTURECHANGED if l.0 != 0 && l.0 != window.0 as isize => {
                BAR.with_borrow_mut(|bar| {
                    if let Some(bar) = bar {
                        bar.down = None;
                    }
                });
            }
            WM_DPICHANGED | WM_DISPLAYCHANGE => {
                let mut place = RECT::default();
                if GetWindowRect(window, &mut place).is_ok() {
                    let (area, dpi) = screen(POINT { x: place.left, y: place.top });
                    put(window, settle(Place { x: place.left, y: place.top }, size(dpi), area));
                    draw();
                }
            }
            _ => return DefWindowProcW(window, message, w, l),
        }
    }
    LRESULT(0)
}

fn moved(window: HWND, at: (i32, i32)) {
    const STILL: i32 = 5;
    let mut leaves = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: window,
        dwHoverTime: 0,
    };
    // SAFETY: the structure lives through the call.
    let _ = unsafe { TrackMouseEvent(&mut leaves) };
    let now = mouse();
    let to = BAR.with_borrow_mut(|bar| {
        let down = bar.as_mut()?.down.as_mut()?;
        let far = (now.x - down.start.0).abs().max((now.y - down.start.1).abs());
        down.drags |= far > STILL;
        down.drags.then_some(Place { x: now.x - down.from.0, y: now.y - down.from.1 })
    });
    match to {
        Some(to) => put(window, to),
        None => heat(button_at(window, at)),
    }
}

fn button_at(window: HWND, at: (i32, i32)) -> Option<Button> {
    // SAFETY: the window is of this thread.
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as f32;
    hit(at.0 as f32 * 96.0 / dpi, at.1 as f32 * 96.0 / dpi)
}

fn heat(button: Option<Button>) {
    let is_new = BAR.with_borrow_mut(|bar| {
        bar.as_mut().is_some_and(|bar| std::mem::replace(&mut bar.hot, button) != button)
    });
    if is_new {
        draw();
    }
}

fn released(window: HWND, at: (i32, i32)) {
    let down = BAR.with_borrow_mut(|bar| bar.as_mut()?.down.take());
    let said = match down {
        None => None,
        Some(down) if down.drags => {
            let mut place = RECT::default();
            // SAFETY: the place lives through the call.
            let _ = unsafe { GetWindowRect(window, &mut place) };
            let (area, dpi) = screen(mouse());
            let place = settle(Place { x: place.left, y: place.top }, size(dpi), area);
            put(window, place);
            draw();
            Some(Said::Moved(place))
        }
        Some(_) => button_at(window, at).map(Said::Pressed),
    };
    let Some(said) = said else { return };
    // taken out while it is told: what it does can need the bar
    let say = BAR.with_borrow_mut(|bar| {
        bar.as_mut().map(|bar| std::mem::replace(&mut bar.say, Box::new(|_| {})))
    });
    if let Some(say) = say {
        say(said);
        BAR.with_borrow_mut(|bar| {
            if let Some(bar) = bar {
                bar.say = say;
            }
        });
    }
}
