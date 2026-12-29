//! Where things are, without a window.

use serde::{Deserialize, Serialize};

/// In points: the pixels of a screen at 100 %.
pub const WIDTH: f32 = 52.0;
pub const HEIGHT: f32 = 198.0;
const SIDE: f32 = 40.0;
const EDGE: f32 = 6.0;
/// From one button to the next.
const STEP: f32 = 44.0;
/// Where the ring of the memory ends.
const TOP: f32 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// Frees memory.
    Free,
    /// Cuts the screen.
    Cut,
    /// Opens the small window.
    Open,
}

pub const BUTTONS: [Button; 3] = [Button::Free, Button::Cut, Button::Open];

/// The corner of the bar, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub x: i32,
    pub y: i32,
}

/// Its corner and its side, in points.
pub fn spot(button: Button) -> (f32, f32, f32) {
    let place = BUTTONS.iter().position(|one| *one == button).unwrap_or(0);
    (EDGE, TOP + STEP * place as f32, SIDE)
}

pub fn hit(x: f32, y: f32) -> Option<Button> {
    BUTTONS.into_iter().find(|button| {
        let (left, top, side) = spot(*button);
        (left..left + side).contains(&x) && (top..top + side).contains(&y)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Area {
    /// At the right, in the middle.
    pub fn first(self, size: (i32, i32)) -> Place {
        Place { x: self.right - size.0, y: (self.top + self.bottom - size.1) / 2 }
    }
}

/// At the nearest side, and whole on the screen. `area`: in pixels, like `size`.
pub fn settle(place: Place, size: (i32, i32), area: Area) -> Place {
    let gap = size.0 / 7;
    let middle = place.x + size.0 / 2;
    let is_left = middle < (area.left + area.right) / 2;
    let x = if is_left { area.left + gap } else { area.right - size.0 - gap };
    let last = (area.bottom - size.1 - gap).max(area.top);
    Place { x, y: place.y.clamp(area.top.min(last), last) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area { left: 0, top: 0, right: 1920, bottom: 1032 };
    const SIZE: (i32, i32) = (52, 198);

    #[test]
    fn each_button_has_its_place() {
        for button in BUTTONS {
            let (x, y, side) = spot(button);
            assert_eq!(hit(x + side / 2.0, y + side / 2.0), Some(button));
            assert!(x + side <= WIDTH && y + side <= HEIGHT);
        }
        assert_eq!(hit(WIDTH / 2.0, 20.0), None);
        assert_eq!(hit(1.0, 80.0), None);
    }

    #[test]
    fn it_goes_to_the_nearest_side() {
        assert_eq!(settle(Place { x: 300, y: 400 }, SIZE, SCREEN), Place { x: 7, y: 400 });
        assert_eq!(settle(Place { x: 1000, y: 400 }, SIZE, SCREEN), Place { x: 1861, y: 400 });
    }

    #[test]
    fn it_is_never_out_of_the_screen() {
        let low = settle(Place { x: 9000, y: 9000 }, SIZE, SCREEN);
        assert_eq!(low, Place { x: 1861, y: 827 });
        assert_eq!(settle(Place { x: -50, y: -50 }, SIZE, SCREEN), Place { x: 7, y: 0 });
        // another screen, at the left of the first one
        let left = Area { left: -1280, top: 100, right: 0, bottom: 800 };
        assert_eq!(settle(Place { x: -1200, y: 0 }, SIZE, left), Place { x: -1273, y: 100 });
        // one that is lower than the bar
        let low = Area { left: 0, top: 0, right: 800, bottom: 150 };
        assert_eq!(settle(Place { x: 0, y: 40 }, SIZE, low).y, 0);
    }

    #[test]
    fn the_first_time_it_is_at_the_right() {
        let first = settle(SCREEN.first(SIZE), SIZE, SCREEN);
        assert_eq!(first, Place { x: 1861, y: 417 });
    }
}
