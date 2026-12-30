//! Check my PC: what is read, the rules that join it, and what the AI gets. Nothing here changes anything.

pub mod ai;
pub mod events;
pub mod facts;
pub mod fixes;
pub(crate) mod heat;
pub mod odd;
pub mod read;
pub mod rules;
pub mod startup;
pub(crate) mod state;
pub mod tries;

pub(crate) use state::expand;
