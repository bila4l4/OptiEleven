//! Colours to tell apart the pieces of something: what is cleaned, what fills a disk. A colour never goes without its name.

/// Neighbours are far from each other, and all of them are seen on the light and on the dark window.
const COLORS: [(u8, u8, u8); 12] = [
    (0x12, 0x9e, 0x90),
    (0x4f, 0x7c, 0xe0),
    (0xe0, 0x8a, 0x2c),
    (0x9a, 0x66, 0xd8),
    (0xd4, 0x56, 0x7c),
    (0x5d, 0xa1, 0x3c),
    (0x2c, 0x9c, 0xc8),
    (0xc7, 0x6a, 0x3f),
    (0x6f, 0x74, 0xd6),
    (0xb8, 0x93, 0x1f),
    (0xb3, 0x5c, 0xb0),
    (0x7a, 0x86, 0x84),
];

pub fn color(index: usize) -> (u8, u8, u8) {
    COLORS[index % COLORS.len()]
}

/// The same colour with white text on it.
pub fn deep(index: usize) -> (u8, u8, u8) {
    let (r, g, b) = color(index);
    let less = |part: u8| (f64::from(part) * 0.62) as u8;
    (less(r), less(g), less(b))
}

#[cfg(test)]
mod tests {
    use super::{COLORS, deep};

    /// As WCAG counts it.
    fn light((r, g, b): (u8, u8, u8)) -> f64 {
        let part = |part: u8| {
            let part = f64::from(part) / 255.0;
            if part <= 0.03928 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * part(r) + 0.7152 * part(g) + 0.0722 * part(b)
    }

    #[test]
    fn white_is_read_on_all_of_them() {
        for index in 0..COLORS.len() {
            let contrast = 1.05 / (light(deep(index)) + 0.05);
            assert!(contrast >= 4.5, "{index}: {contrast}");
        }
    }
}
