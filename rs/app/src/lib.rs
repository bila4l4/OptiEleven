//! The window. See `design/2026-12-28-optieleven-3.md`.

#[cfg(feature = "demo")]
pub mod demo;
#[cfg(feature = "demo")]
pub mod demo_games;
pub mod drawing;
pub mod games;
pub mod net;
pub mod picture;
pub mod shelf;
pub mod state;
pub mod this_pc;
pub mod worker;
