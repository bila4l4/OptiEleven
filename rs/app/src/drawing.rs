//! The ring of the antivirus programs, in SVG.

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
    let mut circles = String::new();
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
        circles += &format!(
            r#"<circle cx="{x:.1}" cy="{y:.1}" r="{size}" fill="{ink}" fill-opacity="{opacity}"/>"#
        );
    }
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {RING} {RING}">{circles}</svg>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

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
