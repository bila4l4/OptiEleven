//! An amount of bytes as a person reads it.

/// `4,2 GB` in Spanish, `4.2 GB` in English, `4,2 Go` in French.
pub fn size(bytes: u64, language: &str) -> String {
    growing(bytes, 1.0, language)
}

/// A part of it, from 0 to 1, always with the letters of the whole: for a number that counts up to it.
pub fn growing(bytes: u64, part: f64, language: &str) -> String {
    const UNITS: [(char, u32); 4] = [('T', 40), ('G', 30), ('M', 20), ('K', 10)];
    let (letter, shift) =
        UNITS.into_iter().find(|(_, shift)| bytes >> shift > 0).unwrap_or(('K', 10));
    let whole = bytes as f64 / (1_u64 << shift) as f64;
    let amount = whole * part;
    let text = match letter {
        'T' | 'G' if whole < 99.95 => format!("{amount:.1}"),
        // less than one is not nothing
        'K' if bytes > 0 => format!("{:.0}", whole.max(1.0) * part),
        _ => format!("{amount:.0}"),
    };
    let comma = matches!(language, "es" | "fr");
    let text = if comma { text.replace('.', ",") } else { text };
    let unit = if language == "fr" { 'o' } else { 'B' };
    format!("{text} {letter}{unit}")
}

/// `12.345` in Spanish, `12,345` in English, `12 345` in French.
pub fn count(number: u64, language: &str) -> String {
    let digits = number.to_string();
    let between = match language {
        "es" => '.',
        "fr" => '\u{202f}',
        _ => ',',
    };
    let mut text = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            text.push(between);
        }
        text.push(digit);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{count, growing, size};

    #[test]
    fn a_large_number_in_threes() {
        assert_eq!(count(7, "es"), "7");
        assert_eq!(count(123, "es"), "123");
        assert_eq!(count(1_234_567, "es"), "1.234.567");
        assert_eq!(count(1234, "en"), "1,234");
        assert_eq!(count(1234, "fr"), "1\u{202f}234");
    }

    #[test]
    fn a_number_that_counts_keeps_its_letters() {
        const GB: u64 = 1 << 30;
        assert_eq!(growing(GB * 16 / 10, 0.0, "es"), "0,0 GB");
        assert_eq!(growing(GB * 16 / 10, 0.5, "es"), "0,8 GB");
        assert_eq!(growing(GB * 16 / 10, 1.0, "es"), size(GB * 16 / 10, "es"));
        assert_eq!(growing(GB * 200, 0.1, "en"), "20 GB");
        assert_eq!(growing(300 << 20, 0.5, "fr"), "150 Mo");
        assert_eq!(growing(1, 0.0, "en"), "0 KB");
    }

    #[test]
    fn as_a_person_reads_it() {
        const GB: u64 = 1 << 30;
        assert_eq!(size(0, "es"), "0 KB");
        assert_eq!(size(1, "es"), "1 KB");
        assert_eq!(size(300 << 20, "es"), "300 MB");
        assert_eq!(size(GB * 42 / 10, "es"), "4,2 GB");
        assert_eq!(size(GB * 42 / 10, "en"), "4.2 GB");
        assert_eq!(size(GB * 42 / 10, "fr"), "4,2 Go");
        assert_eq!(size(GB * 931, "ar"), "931 GB");
        assert_eq!(size(GB * 1536, "en"), "1.5 TB");
    }
}
