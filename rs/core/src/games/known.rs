//! Well known games that are not on Steam. Their requirements are the ones that each maker publishes, copied by hand in
//! December 2026. Roblox does not name parts: "a laptop of less than three years with integrated graphics" is written here
//! as the graphics that those have.

use serde::Deserialize;

use super::answer::Asks;
use super::steam::Details;

#[derive(Clone, Debug, Deserialize)]
pub struct Known {
    pub id: String,
    pub name: String,
    /// The page of the maker.
    pub link: String,
    /// How people call it.
    #[serde(default)]
    pub also: String,
    pub min: String,
    pub rec: String,
}

impl Known {
    pub fn details(&self) -> Details {
        Details {
            name: self.name.clone(),
            picture: None,
            min: self.min.clone(),
            rec: self.rec.clone(),
        }
    }

    pub fn asks(&self) -> Asks {
        self.details().asks()
    }
}

pub fn known() -> Vec<Known> {
    serde_json::from_str(include_str!("known.json")).expect("a test reads it")
}
