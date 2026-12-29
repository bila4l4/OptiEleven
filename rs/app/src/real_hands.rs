//! The tools on this PC.

use optieleven_core::opening;

use crate::hands::{Hands, Opening};
use crate::icon;

pub struct RealHands;

impl Hands for RealHands {
    fn openings(&self) -> Vec<Opening> {
        let all = opening::all().into_iter();
        all.map(|opens| Opening { icon: opens.path.as_deref().and_then(icon::of), opens }).collect()
    }
}
