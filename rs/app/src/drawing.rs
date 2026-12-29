//! The small drawing of each setting, in SVG: what the person has now, and what they get.

/// Which one goes with a tweak of the catalogue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Drawing {
    Ads,
    Signal,
    Effects,
    Taskbar,
    Gauge,
    Pause,
    Cores,
    Mouse,
    Drive,
    Data,
    Remove,
    Clock,
    File,
    Menu,
    Key,
    Record,
    Place,
}

impl Drawing {
    pub fn of(id: &str) -> Self {
        match id {
            "priv-ads" | "priv-feedback" | "priv-bing" | "app-xbox-popup" => Self::Ads,
            "game-windowed" | "lat-pcie" | "svc-netdisc" => Self::Signal,
            "perf-visual" => Self::Effects,
            "priv-widgets" | "ui-taskbar" | "ui-endtask" => Self::Taskbar,
            "perf-powermode" | "game-mode" | "lat-usb" => Self::Gauge,
            "perf-bgapps" | "priv-edge" | "svc-print" => Self::Pause,
            "game-hags" | "wu-drivers" => Self::Cores,
            "game-mouse" => Self::Mouse,
            "perf-hibernate" | "perf-faststartup" | "svc-search" => Self::Drive,
            "wu-activehours" | "wu-feature" | "priv-activity" => Self::Clock,
            "ui-ext" => Self::File,
            "ui-context" => Self::Menu,
            "game-sticky" | "priv-input" => Self::Key,
            "game-dvr" | "priv-ai" => Self::Record,
            "svc-geo" => Self::Place,
            _ if id.starts_with("app-") => Self::Remove,
            // what is sent out of the PC, which is most of the rest
            _ => Self::Data,
        }
    }
}

/// The colours of a drawing, as `#rrggbb`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint {
    pub accent: &'static str,
    pub paper: &'static str,
    pub track: &'static str,
    pub amber: &'static str,
    pub ink: &'static str,
}

impl Paint {
    pub fn of(dark: bool) -> Self {
        if dark {
            Self {
                accent: "#55cdbf",
                paper: "#454d4b",
                track: "#5b6462",
                amber: "#f5c95c",
                ink: "#f2f5f4",
            }
        } else {
            Self {
                accent: "#0b766c",
                paper: "#d5e3e0",
                track: "#b9c9c6",
                amber: "#f2a72b",
                ink: "#1c2423",
            }
        }
    }
}

struct Svg(String);

impl Svg {
    fn rect(&mut self, at: (i32, i32), size: (i32, i32), color: &str, opacity: f32, round: i32) {
        let ((x, y), (w, h)) = (at, size);
        self.0 += &format!(
            r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{round}" fill="{color}" fill-opacity="{opacity}"/>"#
        );
    }

    fn line(&mut self, path: &str, color: &str, width: f32) {
        self.0 += &format!(
            r#"<path d="{path}" fill="none" stroke="{color}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/>"#
        );
    }

    fn dot(&mut self, at: (i32, i32), radius: i32, color: &str) {
        let (x, y) = at;
        self.0 += &format!(r#"<circle cx="{x}" cy="{y}" r="{radius}" fill="{color}"/>"#);
    }
}

pub const WIDTH: f64 = 104.0;
pub const HEIGHT: f64 = 62.0;

/// The side of the ring, in its own points.
pub const RING: f64 = 260.0;

/// One dot for each antivirus that looked at the file. The ones that flag it are bigger, and go first.
/// `None`: nobody has looked.
pub fn ring(engines: Option<(u32, u32)>, ink: &str) -> String {
    /// As many as VirusTotal usually has.
    const USUAL: u32 = 70;
    let (flagged, all) = engines.unwrap_or((0, USUAL));
    // more or less than this would not look like a ring, and an odd one breaks the pattern where it closes
    let dots = all.clamp(40, 100).next_multiple_of(2);
    let mut s = Svg(String::new());
    for i in 0..dots {
        let turn = (f64::from(i) / f64::from(dots) - 0.25) * std::f64::consts::TAU;
        let far = if i % 2 == 0 { 102.0 } else { 116.0 };
        let (x, y) = (130.0 + turn.cos() * far, 130.0 + turn.sin() * far);
        let (size, opacity) = match engines {
            None => (4.5, 0.3),
            Some(_) if i < flagged => (6.5, 1.0),
            Some(_) if flagged == 0 => (4.5, 1.0),
            Some(_) => (4.5, 0.4),
        };
        s.0 += &format!(
            r#"<circle cx="{x:.1}" cy="{y:.1}" r="{size}" fill="{ink}" fill-opacity="{opacity}"/>"#
        );
    }
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {RING} {RING}">{}</svg>"#, s.0)
}

/// `on`: as it is with the setting applied.
pub fn svg(drawing: Drawing, on: bool, paint: Paint) -> String {
    let Paint { accent, paper, track, amber, ink } = paint;
    let mut s = Svg(String::new());
    let pick = |yes, no| if on { yes } else { no };
    match drawing {
        Drawing::Ads => {
            s.rect((22, 8), (60, 46), paper, 1.0, 4);
            for i in 0..3 {
                s.rect((28 + i * 18, 14), (14, 12), accent, 1.0, 2);
            }
            s.rect((28, 31), (48, 17), pick(track, amber), if on { 0.45 } else { 1.0 }, 2);
        }
        Drawing::Signal => {
            let calm = "M8 34C30 22 74 22 96 30";
            let rough = "M8 34l12-20 9 32 10-28 10 34 11-30 10 22 12-26 14 24";
            s.line(pick(calm, rough), pick(accent, amber), 3.5);
        }
        Drawing::Effects => {
            if !on {
                s.rect((30, 16), (58, 40), ink, 0.12, 6);
                s.rect((26, 12), (58, 40), ink, 0.12, 6);
            }
            s.rect((20, 8), (56, 38), paper, 1.0, if on { 1 } else { 6 });
            s.rect((20, 8), (56, 9), accent, 1.0, if on { 1 } else { 4 });
        }
        Drawing::Taskbar => {
            s.rect((6, 46), (92, 11), paper, 1.0, 2);
            for i in 0..3 {
                s.rect((40 + i * 9, 49), (5, 5), accent, 1.0, 1);
            }
            if !on {
                s.rect((8, 6), (34, 37), amber, 1.0, 3);
                s.rect((13, 12), (24, 5), "#ffffff", 0.85, 2);
                s.rect((13, 21), (16, 5), "#ffffff", 0.85, 2);
            }
        }
        Drawing::Gauge => {
            s.line("M26 48a26 26 0 0 1 52 0", track, 7.0);
            s.line(pick("M52 48L70 39", "M52 48L40 32"), pick(accent, amber), 4.0);
            s.dot((52, 48), 4, ink);
        }
        Drawing::Pause => {
            for i in 0..3 {
                let quiet = on && i > 0;
                let at = (14 + i * 27, 18);
                s.rect(at, (22, 26), if quiet { track } else { accent }, 1.0, 4);
                if quiet {
                    s.rect((at.0 + 6, 25), (3, 12), paper, 1.0, 1);
                    s.rect((at.0 + 13, 25), (3, 12), paper, 1.0, 1);
                }
            }
        }
        Drawing::Cores => {
            for i in 0..8 {
                let at = (18 + i % 4 * 18, if i > 3 { 32 } else { 12 });
                s.rect(at, (14, 16), if on || i < 3 { accent } else { track }, 1.0, 3);
            }
        }
        Drawing::Mouse => {
            let color = pick(accent, amber);
            s.line(pick("M12 50L74 18", "M12 50C44 50 28 18 74 18"), color, 3.0);
            s.0 += &format!(r#"<path d="M78 10v18l5-5h7Z" fill="{ink}"/>"#);
        }
        Drawing::Drive => {
            s.rect((12, 18), (80, 10), track, 1.0, 4);
            s.rect((12, 18), (if on { 30 } else { 68 }, 10), pick(accent, amber), 1.0, 4);
            s.rect((12, 36), (22, 8), accent, 1.0, 4);
        }
        Drawing::Data => {
            s.rect((14, 14), (42, 34), paper, 1.0, 3);
            s.rect((14, 14), (42, 8), accent, 1.0, 2);
            if on {
                s.line("M66 20v24", accent, 4.0);
            } else {
                s.line("M62 31h26M80 23l9 8-9 8", amber, 3.5);
            }
        }
        Drawing::Remove => {
            for i in 0..3 {
                let at = (14 + i * 27, 18);
                match (i, on) {
                    (1, true) => s.rect(at, (22, 26), track, 0.45, 4),
                    (1, false) => s.rect(at, (22, 26), amber, 1.0, 4),
                    _ => s.rect(at, (22, 26), accent, 1.0, 4),
                }
            }
        }
        Drawing::Clock => {
            s.dot((52, 31), 23, paper);
            s.line(pick("M52 31V16M52 31L63 37", "M52 31V16M52 31L41 37"), ink, 3.0);
            s.line(
                pick("M52 8A23 23 0 0 1 75 31", "M52 8A23 23 0 1 1 29 31"),
                pick(accent, amber),
                5.0,
            );
        }
        Drawing::File => {
            s.rect((14, 10), (34, 42), paper, 1.0, 3);
            s.rect((20, 20), (22, 4), accent, 1.0, 2);
            s.rect((20, 29), (16, 4), accent, 1.0, 2);
            s.dot((58, 44), 3, pick(accent, track));
            for i in 0..3 {
                s.rect((65 + i * 9, 36), (6, 11), pick(accent, track), 1.0, 2);
            }
        }
        Drawing::Menu => {
            let rows = if on { 5 } else { 2 };
            s.rect((28, 6), (48, 50), paper, 1.0, 4);
            for i in 0..rows {
                s.rect((34, 12 + i * 9), (36, 4), accent, 1.0, 2);
            }
            if !on {
                s.rect((34, 38), (36, 10), amber, 1.0, 2);
            }
        }
        Drawing::Key => {
            s.rect((14, 14), (76, 34), paper, 1.0, 5);
            for i in 0..4 {
                s.rect((21 + i * 17, 20), (11, 9), accent, 1.0, 2);
            }
            s.rect((21, 34), (62, 8), pick(accent, amber), 1.0, 2);
        }
        Drawing::Record => {
            s.rect((18, 10), (68, 42), paper, 1.0, 4);
            if on {
                s.line("M40 40L64 22", track, 4.0);
            } else {
                s.dot((52, 31), 10, amber);
            }
            s.rect((24, 16), (12, 5), accent, 1.0, 2);
        }
        Drawing::Place => {
            s.rect((14, 12), (76, 38), paper, 1.0, 4);
            s.line("M14 38L40 24L62 36L90 20", accent, 3.0);
            if !on {
                s.dot((52, 22), 9, amber);
                s.line("M52 31V38", amber, 4.0);
            }
        }
    }
    let content = s.0;
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}">{content}</svg>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use optieleven_core::catalog::built_in;

    #[test]
    fn on_and_off_can_be_told_apart() {
        for t in built_in().tweaks {
            let drawing = Drawing::of(&t.id);
            for dark in [true, false] {
                let [on, off] = [true, false].map(|on| svg(drawing, on, Paint::of(dark)));
                assert_ne!(on, off, "{}", t.id);
            }
        }
    }

    #[test]
    fn a_dot_for_each_antivirus() {
        let ring = |engines| ring(engines, "#ffffff");
        assert_eq!(ring(Some((3, 66))).matches("<circle").count(), 66);
        assert_eq!(ring(Some((3, 66))).matches(r#"r="6.5""#).count(), 3);
        assert_eq!(ring(None).matches("<circle").count(), 70);
        assert_eq!(ring(Some((0, 71))).matches("<circle").count(), 72);
        // a wrong answer does not draw a million dots
        assert_eq!(ring(Some((0, u32::MAX))).matches("<circle").count(), 100);
        assert_eq!(ring(Some((0, 0))).matches("<circle").count(), 40);
    }
}
