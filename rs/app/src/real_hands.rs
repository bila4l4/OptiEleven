//! The tools on this PC.

use optieleven_core::clean::places::Places;
use optieleven_core::clean::{self, Junk, Side};
use optieleven_core::opening;

use crate::hands::{Hands, Opening};
use crate::icon;

pub struct RealHands;

impl Hands for RealHands {
    fn openings(&self) -> Vec<Opening> {
        let all = opening::all().into_iter();
        all.map(|opens| Opening { icon: opens.path.as_deref().and_then(icon::of), opens }).collect()
    }

    fn measure(&self, measured: &(dyn Fn(Junk, Option<u64>) + Sync)) {
        let Ok(places) = Places::of_this_pc() else {
            return Junk::ALL.into_iter().for_each(|junk| measured(junk, None));
        };
        // side by side: one with many files does not make the others wait
        std::thread::scope(|scope| {
            for junk in Junk::ALL {
                let places = &places;
                scope.spawn(move || {
                    let sides = [Side::Person, Side::Windows].into_iter();
                    let sides = sides.filter(|side| junk.is_of(*side));
                    let all: Vec<_> =
                        sides.map(|side| clean::measure(junk, side, places)).collect();
                    measured(junk, all.into_iter().sum());
                });
            }
        });
    }

    fn clean(&self, junk: Junk, gone: &mut dyn FnMut(u64)) -> Result<(), String> {
        let places = Places::of_this_pc().map_err(|e| e.message)?;
        clean::clean(junk, Side::Person, &places, gone).map(drop).map_err(|e| e.message)
    }
}
