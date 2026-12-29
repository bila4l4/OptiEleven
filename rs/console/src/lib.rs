//! OptiEleven from the terminal: what is asked, and what comes out.

use std::path::PathBuf;

use optieleven_core::catalog::{Risk, Tweak};
use optieleven_core::words::Words;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    /// The state of each tweak. It changes nothing.
    Status,
    Preset(Preset),
    /// The file that Settings saves.
    Profile(PathBuf),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Recommended,
    Advanced,
}

pub const HELP: &str = "OptiEleven-Console --status
OptiEleven-Console --preset recommended|advanced
OptiEleven-Console --profile <profile.json>";

impl Order {
    /// The words of 2.9 are understood too, so that a script goes on working. `None`: not one of these, or more than one.
    pub fn of(words: impl IntoIterator<Item = String>) -> Option<Self> {
        let mut words = words.into_iter();
        let mut order = None;
        while let Some(word) = words.next() {
            let one = match word.strip_prefix('-')?.trim_start_matches('-').to_lowercase().as_str()
            {
                // here there is never a window
                "nogui" => continue,
                "status" => Self::Status,
                "preset" => Self::Preset(match words.next()?.to_lowercase().as_str() {
                    "recommended" | "recomendado" => Preset::Recommended,
                    "advanced" | "avanzado" | "competitivo" => Preset::Advanced,
                    _ => return None,
                }),
                "profile" | "config" => Self::Profile(words.next()?.into()),
                _ => return None,
            };
            if order.replace(one).is_some() {
                return None;
            }
        }
        order
    }
}

/// Whether it is on. `None`: it does not apply to this PC, or it cannot be known.
pub type State<'a> = &'a dyn Fn(&Tweak) -> Option<bool>;

/// What nobody can undo is left for the window, where the person reads it before.
fn can_turn_on(t: &Tweak) -> bool {
    t.reversible && !t.retired
}

pub fn chosen(tweaks: &[Tweak], preset: Preset, state: State) -> Vec<String> {
    let name = match preset {
        Preset::Recommended => "recommended",
        Preset::Advanced => "advanced",
    };
    let own = tweaks.iter().filter(|t| can_turn_on(t) && t.presets.iter().any(|one| one == name));
    own.filter(|t| state(t) == Some(false)).map(|t| t.id.clone()).collect()
}

/// What to turn on, and what is left out: it has no undo, or this version does not know it.
pub fn of_profile(tweaks: &[Tweak], ids: &[String], state: State) -> (Vec<String>, Vec<String>) {
    let (mut take, mut out) = (Vec::new(), Vec::new());
    for id in ids {
        match tweaks.iter().find(|t| t.id == *id).filter(|t| can_turn_on(t)) {
            Some(t) if state(t) == Some(false) => take.push(id.clone()),
            Some(_) => {}
            None => out.push(id.clone()),
        }
    }
    (take, out)
}

pub fn table(tweaks: &[Tweak], words: &Words, state: State) -> String {
    let head = ["Categoría", "Ajuste", "Riesgo", "Aplicado"].map(|name| words.t(name));
    let mut rows = vec![head.clone(), head.map(|name| "-".repeat(name.chars().count()))];
    for t in tweaks.iter().filter(|t| !t.retired) {
        let risk = match t.risk {
            Risk::Safe => "Seguro",
            Risk::Moderate => "Moderado",
            Risk::Advanced => "Avanzado",
        };
        let on = match state(t) {
            Some(true) => words.t("sí"),
            Some(false) => words.t("no"),
            None => "-".into(),
        };
        rows.push([words.t(&t.category), words.of(&t.name), words.t(risk), on]);
    }
    let long = |text: &String| text.chars().count();
    let widths: [usize; 4] =
        std::array::from_fn(|at| rows.iter().map(|row| long(&row[at])).max().unwrap_or(0));
    let mut text = String::new();
    for row in &rows {
        let mut line = String::new();
        for (cell, width) in row.iter().zip(widths) {
            line.push_str(cell);
            line.push_str(&" ".repeat(width - long(cell) + 2));
        }
        text.push_str(line.trim_end());
        text.push('\n');
    }
    text
}
