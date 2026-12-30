//! Pictures of what is drawn on the desktop, without a window: `cargo run -p optieleven-bar --example pictures -- folder`.

use optieleven_bar::moment::{Moment, picture};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).ok_or("which folder?")?);
    for (name, light, right_to_left) in
        [("dark", false, false), ("light", true, false), ("arabic", false, true)]
    {
        for at in [60, 160, 300, 420, 560, 800, 1100, 1300, 1450, 1650, 1950, 2280] {
            let label = if right_to_left { "ذاكرة محررة" } else { "Memoria liberada" };
            let what = Moment {
                number: Box::new(|part| format!("{:.1} GB", 1.6 * part).replace('.', ",")),
                label: label.into(),
                right_to_left,
                light: Some(light),
                still: false,
            };
            let (size, pixels) = picture(&what, at as f32, 144)?;
            write(&folder.join(format!("moment-{name}-{at:04}.bgra")), size, &pixels)?;
        }
    }
    Ok(())
}

/// Its width, its height and its points.
fn write(file: &std::path::Path, size: (i32, i32), pixels: &[u8]) -> std::io::Result<()> {
    let mut all: Vec<u8> = [size.0, size.1].into_iter().flat_map(i32::to_le_bytes).collect();
    all.extend(pixels);
    std::fs::write(file, all)
}
