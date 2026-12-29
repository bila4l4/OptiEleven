//! The window. See `design/2026-12-28-optieleven-3.md`.

pub mod check;
#[cfg(feature = "demo")]
pub mod demo;
#[cfg(feature = "demo")]
pub mod demo_check;
#[cfg(feature = "demo")]
pub mod demo_files;
#[cfg(feature = "demo")]
pub mod demo_games;
pub mod doctor;
pub mod drawing;
pub mod files;
pub mod games;
pub mod guard;
pub mod key;
pub mod net;
pub mod pc;
pub mod picture;
pub mod shelf;
pub mod state;
pub mod this_pc;
pub mod worker;
