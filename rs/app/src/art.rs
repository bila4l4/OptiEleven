//! The colour drawings of the window: the ones that Windows 11 and Office use, from Fluent UI System Icons and Fluent
//! Emoji (Microsoft, MIT). The files are in `assets/icons`.

use crate::state::Page;

static ICONS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/icons.rs"));

/// The file of a drawing: an SVG, or a PNG for the ones with effects that Windows does not draw in an SVG.
pub fn file(name: &str) -> Option<&'static [u8]> {
    let place = ICONS.binary_search_by_key(&name, |(name, _)| name).ok()?;
    Some(ICONS[place].1)
}

pub fn is_svg(file: &[u8]) -> bool {
    file.starts_with(b"<svg")
}

pub fn of_page(page: Page) -> &'static str {
    match page {
        Page::Home => "home",
        Page::Check => "search_sparkle",
        Page::Optimize => "gauge",
        Page::Games => "video_game",
        Page::Files => "shield_checkmark",
        Page::Clean => "broom",
        Page::Programs => "apps",
        Page::Repair => "wrench_screwdriver",
        Page::History => "history",
        Page::Settings => "settings",
    }
}

/// Each setting of the catalogue has its own.
pub fn of_tweak(id: &str) -> &'static str {
    match id {
        "wu-activehours" => "calendar_clock",
        "wu-delivery" => "share_android",
        "wu-drivers" => "puzzle_piece",
        "wu-feature" => "calendar_sync",
        "app-debloat" => "apps",
        "app-onedrive" => "cloud_dismiss",
        "app-phonelink" => "phone_laptop",
        "app-xbox-popup" => "alert_badge",
        "app-xbox" => "game_chat",
        "ui-context" => "text_bullet_list_square",
        "ui-endtask" => "dismiss_circle",
        "ui-ext" => "document_text",
        "ui-taskbar" => "pin",
        "game-dvr" => "video",
        "game-hags" => "fast_forward_circle",
        "game-mode" => "video_game",
        "game-mouse" => "computer_mouse",
        "game-sticky" => "keyboard",
        "game-windowed" => "content_view",
        "lat-pcie" => "high_voltage",
        "lat-usb" => "electric_plug",
        "priv-activity" => "history",
        "priv-ads" => "megaphone_loud",
        "priv-ai" => "bot_sparkle",
        "priv-bing" => "search_visual",
        "priv-devtools" => "code_block",
        "priv-edge" => "globe",
        "priv-feedback" => "person_feedback",
        "priv-input" => "mic",
        "priv-office" => "briefcase",
        "priv-telemetry" => "shield",
        "priv-widgets" => "news",
        "svc-telemetry" => "lock_shield",
        "perf-bgapps" => "building_store",
        "perf-faststartup" => "arrow_sync",
        "perf-hibernate" => "crescent_moon",
        "perf-powermode" => "gauge",
        "perf-visual" => "design_ideas",
        "svc-geo" => "location_ripple",
        "svc-netdisc" => "org",
        "svc-print" => "printer",
        "svc-search" => "document_folder",
        _ => "settings",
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
        assert!(!names.contains(&"settings"));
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
    fn windows_can_draw_all_of_them() {
        for (name, file) in ICONS {
            let is_png = file.starts_with(b"\x89PNG");
            assert!(is_svg(file) != is_png, "{name}");
            let text = String::from_utf8_lossy(file);
            let space = "xmlns=\"http://www.w3.org/2000/svg\"";
            assert!(is_png || text.contains(space), "{name}");
            assert!(!text.contains("<filter") && !text.contains("<mask"), "{name}");
        }
    }
}
