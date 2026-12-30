//! The drawings of the window: a white one of Solar (480 Design, CC BY 4.0) on a square of colour. The files are in
//! `assets/icons`.

use optieleven_core::tools::defaults::Kind;
use optieleven_core::tools::toolbox::Tool;

use crate::state::Page;

static ICONS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/icons.rs"));

/// The SVG of a drawing.
pub fn file(name: &str) -> Option<&'static [u8]> {
    let place = ICONS.binary_search_by_key(&name, |(name, _)| name).ok()?;
    Some(ICONS[place].1)
}

pub fn of_page(page: Page) -> &'static str {
    match page {
        Page::Home => "house",
        Page::Check => "heart_pulse",
        Page::Optimize => "rocket",
        Page::Games => "video_game",
        Page::Files => "shield",
        Page::Clean => "broom",
        Page::Programs => "package",
        Page::Repair => "hammer",
        Page::Tools => "tools",
        Page::History => "history",
        Page::Settings => "gear",
        Page::Slow => "speed",
    }
}

pub fn of_tool(tool: Tool) -> &'static str {
    match tool {
        Tool::Cut => "scissors",
        Tool::Pictures => "picture",
        Tool::Recorder => "microphone",
        Tool::Translator => "globe",
        Tool::Store => "store",
        Tool::Calculator => "calculator",
        Tool::Tasks => "list",
        Tool::Volume => "volume",
        Tool::NightLight => "moon",
        Tool::Notes => "notes",
        Tool::Magnifier => "magnifier",
        Tool::Captions => "subtitles",
        Tool::Keyboard => "keyboard",
        Tool::Info => "laptop",
        Tool::Monitor => "speed",
        Tool::Devices => "chip",
    }
}

pub fn of_kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Browser => "globe",
        Kind::Mail => "mail",
        Kind::Pdf => "document",
        Kind::Photos => "picture",
        Kind::Videos => "film",
        Kind::Music => "music",
    }
}

/// Each setting of the catalogue has its own.
pub fn of_tweak(id: &str) -> &'static str {
    match id {
        "wu-activehours" => "alarm_clock",
        "wu-delivery" => "share",
        "wu-drivers" => "nut",
        "wu-feature" => "calendar",
        "app-debloat" => "wastebasket",
        "app-onedrive" => "cloud",
        "app-phonelink" => "phone",
        "app-xbox-popup" => "bell_off",
        "app-xbox" => "console",
        "ui-context" => "list",
        "ui-endtask" => "stop",
        "ui-ext" => "document",
        "ui-taskbar" => "pushpin",
        "game-dvr" => "video_camera",
        "game-hags" => "cpu_bolt",
        "game-mode" => "trophy",
        "game-mouse" => "mouse",
        "game-sticky" => "keyboard",
        "game-windowed" => "desktop",
        "lat-pcie" => "plug",
        "lat-usb" => "usb",
        "priv-activity" => "eye_closed",
        "priv-ads" => "megaphone_off",
        "priv-ai" => "magic_wand",
        "priv-bing" => "magnifier",
        "priv-devtools" => "code",
        "priv-edge" => "globe",
        "priv-feedback" => "chat",
        "priv-input" => "microphone",
        "priv-office" => "briefcase",
        "priv-telemetry" => "radar",
        "priv-widgets" => "widgets",
        "svc-telemetry" => "lock",
        "perf-bgapps" => "moon_sleep",
        "perf-faststartup" => "power",
        "perf-hibernate" => "moon",
        "perf-powermode" => "bolt",
        "perf-visual" => "swatches",
        "svc-geo" => "map_pin",
        "svc-netdisc" => "folder_files",
        "svc-print" => "printer",
        "svc-search" => "folder_search",
        _ => "gear",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use optieleven_core::catalog::built_in;

    use super::*;

    #[test]
    fn each_setting_has_its_own_drawing() {
        let shown = built_in().tweaks.into_iter().filter(|t| !t.retired);
        let names: Vec<_> = shown.map(|t| of_tweak(&t.id)).collect();
        assert!(!names.contains(&"gear"));
        assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), names.len());
        assert!(names.iter().all(|name| file(name).is_some()));
    }

    #[test]
    fn each_page_has_its_own_drawing() {
        let names: BTreeSet<_> = Page::ALL.map(of_page).into();
        assert_eq!(names.len(), Page::ALL.len());
        assert!(names.iter().all(|name| file(name).is_some()));
    }

    #[test]
    fn each_tool_and_each_kind_has_its_own_drawing() {
        let names: BTreeSet<_> = Tool::ALL.map(of_tool).into();
        assert_eq!(names.len(), Tool::ALL.len());
        let kinds: BTreeSet<_> = Kind::ALL.map(of_kind).into();
        assert_eq!(kinds.len(), Kind::ALL.len());
        assert!(names.iter().chain(&kinds).all(|name| file(name).is_some()));
    }

    #[test]
    fn windows_can_draw_all_of_them() {
        for (name, file) in ICONS {
            let text = String::from_utf8_lossy(file);
            let start = "<svg xmlns=\"http://www.w3.org/2000/svg\"";
            assert!(text.starts_with(start), "{name}");
            assert!(!text.contains("<filter") && !text.contains("<mask"), "{name}");
        }
    }
}
