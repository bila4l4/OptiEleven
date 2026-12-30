//! The floating bar with made-up numbers, to see it. Its buttons only change them.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use optieleven_bar::moment::{self, Moment};
use optieleven_bar::{Bar, Button, Said};
use optieleven_core::size::growing;
use optieleven_core::words::Words;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, SetTimer, WM_TIMER,
};

use crate::tray::bar_texts;

/// What is seen when memory was freed, five times.
pub fn moments(language: &str, light: Option<bool>) {
    let words = Words::new(language);
    let language = words.language();
    for bytes in [1_640_u64 << 20, 820 << 20, 2_900 << 20, 1_210 << 20, 640 << 20] {
        moment::show(Moment {
            number: Box::new(move |part| growing(bytes, part.into(), language)),
            label: words.t("Memoria liberada"),
            right_to_left: words.right_to_left(),
            light,
            still: false,
        });
        std::thread::sleep(Duration::from_secs(4));
    }
}

/// Until somebody ends the program.
pub fn run(language: &str) -> windows::core::Result<()> {
    let used = Rc::new(Cell::new(0.58));
    let press = used.clone();
    let say = move |said| {
        if let Said::Pressed(Button::Free) = said {
            press.set(0.41);
        }
    };
    let bar = Bar::open(None, bar_texts(&Words::new(language)), used.get(), Box::new(say))?;
    // SAFETY: the messages are of this thread.
    unsafe {
        SetTimer(None, 0, 1000, None);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            if message.message == WM_TIMER && message.hwnd.is_invalid() {
                used.set((used.get() + 0.01).min(0.9));
                bar.tell(used.get());
            }
            DispatchMessageW(&message);
        }
    }
    Ok(())
}
