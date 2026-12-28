use optieleven_core::games::parts::{Brand, cpu, cpus, gpu, gpus, graphics_of};

fn card(name: &str) -> f64 {
    gpu(name).unwrap_or_else(|| panic!("not known: {name}")).points
}

fn chip(name: &str) -> f64 {
    cpu(name).unwrap_or_else(|| panic!("not known: {name}")).points
}

fn goes_up(names: &[&str], points: fn(&str) -> f64) {
    for two in names.windows(2) {
        assert!(points(two[0]) < points(two[1]), "{} is not under {}", two[0], two[1]);
    }
}

#[test]
fn cards_go_in_order() {
    goes_up(
        &[
            "GeForce GTX 1050",
            "GeForce GTX 1050 Ti",
            "GeForce GTX 1060 3GB",
            "NVIDIA GeForce GTX 1060 6GB",
            "GTX 1070",
            "GTX 1080",
            "GTX 1080 Ti",
        ],
        card,
    );
    goes_up(&["RTX 3050", "RTX 3060", "RTX 3060 Ti", "RTX 3070", "RTX 3080", "RTX 3090"], card);
    goes_up(
        &[
            "RTX 4060",
            "RTX 4060 Ti",
            "RTX 4070",
            "RTX 4070 SUPER",
            "RTX 4070 Ti",
            "RTX 4070 Ti SUPER",
            "RTX 4080",
            "RTX 4090",
        ],
        card,
    );
    goes_up(&["RTX 5060", "RTX 5060 Ti", "RTX 5070", "RTX 5070 Ti", "RTX 5080", "RTX 5090"], card);
    goes_up(
        &[
            "Radeon RX 6400",
            "RX 6500 XT",
            "RX 6600",
            "RX 6600 XT",
            "RX 6700 XT",
            "RX 6800",
            "RX 6800 XT",
            "RX 6900 XT",
        ],
        card,
    );
    goes_up(&["RX 7600", "RX 7700 XT", "RX 7800 XT", "RX 7900 XT", "RX 7900 XTX"], card);
    goes_up(
        &["Intel Arc A380", "Intel(R) Arc(TM) A580 Graphics", "Arc A750", "Arc A770", "Arc B580"],
        card,
    );
    assert_eq!(card("NVIDIA GeForce GTX 1060 6GB"), 100.0);
}

#[test]
fn a_laptop_card_is_under_the_one_of_a_tower() {
    for name in ["RTX 3070", "RTX 4060", "RTX 4090", "RTX 5080", "GTX 1660 Ti"] {
        assert!(card(&format!("NVIDIA GeForce {name} Laptop GPU")) < card(name), "{name}");
    }
    assert!(card("GeForce GTX 960M") < card("GeForce GTX 960"));
    assert!(card("NVIDIA GeForce RTX 2070 with Max-Q Design") < card("RTX 2070"));
}

#[test]
fn knows_the_graphics_inside_a_processor() {
    for name in [
        "Intel(R) UHD Graphics 630",
        "Intel(R) HD Graphics 4000",
        "Intel(R) Iris(R) Xe Graphics",
        "AMD Radeon(TM) Vega 8 Graphics",
        "AMD Radeon 780M Graphics",
        "Intel(R) Arc(TM) 140V GPU (16GB)",
    ] {
        assert!(gpu(name).is_some_and(|g| g.integrated), "{name}");
    }
    assert!(!gpu("AMD Radeon RX Vega 56").unwrap().integrated);
    // the name says nothing: the processor does
    assert_eq!(gpu("AMD Radeon(TM) Graphics"), None);
    assert_eq!(gpu("Intel(R) UHD Graphics"), None);
    let of = |name: &str| graphics_of(name).map(|g| g.points);
    assert_eq!(of("AMD Ryzen 5 PRO 6650U with Radeon Graphics"), Some(card("Radeon 660M")));
    assert_eq!(of("AMD Ryzen 7 6800H with Radeon Graphics"), Some(card("Radeon 680M")));
    assert!(of("AMD Ryzen 5 5600G with Radeon Graphics").is_some());
    assert!(of("12th Gen Intel(R) Core(TM) i5-12400").is_some());
    assert_eq!(of("A processor of tomorrow"), None);
}

#[test]
fn does_not_guess_a_card() {
    for name in [
        "",
        "Virtual Display Driver",
        "Microsoft Basic Render Driver",
        "NVIDIA GeForce RTX 9999",
        "Card with 4GB",
        "DirectX 11 compatible",
        "NVIDIA & AMD (1GB VRAM)",
        "Shader Model 5.0",
    ] {
        assert_eq!(gpu(name), None, "{name}");
    }
}

#[test]
fn finds_every_card_of_a_line() {
    let count = |text: &str| gpus(text).len();
    assert_eq!(count("AMD Radeon™ RX 470, NVIDIA® GeForce® GTX 970 / 1060 or Intel® Arc™ A580"), 4);
    assert_eq!(count("Nvidia 2060 Super / RX 5700 XT / Intel Arc A580 (8GB+ of VRAM)"), 3);
    assert_eq!(count("NVIDIA GeForce GTX 770 2GB / AMD Radeon R9 280 3GB"), 2);
    assert_eq!(count("AMD Radeon RX 6600XT or GeForce GTX1660Ti"), 2);
    assert_eq!(
        count("NVIDIA® GeForce® RTX 2060 Super(VRAM 8GB) or　AMD Radeon™  RX 6600(VRAM 8GB)"),
        2
    );
    assert_eq!(card("RX 6600XT"), card("RX 6600 XT"));
    // the same number is another card in the other brand
    let both = gpus("GTX 580 / RX 580");
    assert_eq!((both[0].brand, both[1].brand), (Brand::Nvidia, Brand::Amd));
    assert!(both[0].points < both[1].points);
}

#[test]
fn processors_go_in_order() {
    goes_up(
        &[
            "Intel Core i5-2500K",
            "Intel Core i5-4590",
            "Intel(R) Core(TM) i5-6600 CPU @ 3.30GHz",
            "Intel Core i5-8400",
            "Core i5-10400",
            "12th Gen Intel(R) Core(TM) i5-12400F",
            "13th Gen Intel(R) Core(TM) i5-13600K",
        ],
        chip,
    );
    goes_up(&["Core i3-10100", "Core i5-10400", "Core i7-10700", "Core i9-10900K"], chip);
    goes_up(
        &[
            "AMD Ryzen 5 1600",
            "AMD Ryzen 5 2600",
            "AMD Ryzen 5 3600",
            "AMD Ryzen 5 5600X",
            "AMD Ryzen 5 7600X",
            "AMD Ryzen 5 9600X",
        ],
        chip,
    );
    goes_up(
        &["AMD FX-4300", "AMD FX-6300", "AMD FX-8350", "AMD Ryzen 3 1200", "AMD Ryzen 7 1700"],
        chip,
    );
    assert!(chip("AMD Ryzen 7 5800X3D") > chip("AMD Ryzen 7 5800X"));
    assert!(chip("Intel Core i7-8550U") < chip("Intel Core i7-8700"));
    assert!(chip("AMD Ryzen 5 PRO 6650U with Radeon Graphics") < chip("AMD Ryzen 5 7600"));
    assert!(chip("Intel(R) Core(TM) Ultra 7 265K") > chip("Intel Core i7-10700"));
    assert!(chip("Core 2 Duo") < chip("Core 2 Quad Q6600"));
    assert!((chip("Intel Core i7-6700") - 100.0).abs() < 5.0);
}

#[test]
fn does_not_guess_a_processor() {
    for name in
        ["", "Snapdragon(R) X Elite - X1E80100", "Virtual CPU", "64-bit processor", "SSE 4.2"]
    {
        assert_eq!(cpu(name), None, "{name}");
    }
}

#[test]
fn reads_processors_by_cores_and_clock() {
    let one = |text: &str| cpus(text).first().unwrap_or_else(|| panic!("{text}")).points;
    assert!(one("Dual Core 2.4 GHz") < one("Quad core 2.4 GHz"));
    assert!(one("2.0 Ghz") < one("Dual Core 3.0 GHz+"));
    assert!(one("Dual Core 3.0 GHz+") < chip("Core i3-6100"));
    // a named one says it better than its clock
    assert_eq!(cpus("Intel Core i5-2500K @ 3.3 GHz").len(), 1);
}

/// What 32 well known games ask for in the store. Whoever makes the game puts the parts of one line as equals, so our
/// points must not say that one is much better than the other.
#[test]
fn agrees_with_what_the_studios_call_equal() {
    let games: Vec<(String, String, String)> =
        serde_json::from_str(include_str!("requirements.json")).unwrap();
    let mut wrong = Vec::new();
    for (game, processors, graphics) in &games {
        let sets = [
            (
                "cards",
                gpus(graphics)
                    .iter()
                    .filter(|g| !g.integrated)
                    .map(|g| g.points)
                    .collect::<Vec<_>>(),
                1.75,
            ),
            ("processors", cpus(processors).iter().map(|c| c.points).collect(), 1.75),
        ];
        for (what, points, most) in sets {
            let (low, high) =
                points.iter().fold((f64::MAX, 0.0_f64), |(l, h), p| (l.min(*p), h.max(*p)));
            if high > low * most {
                wrong.push(format!("{game}, {what}: {points:.0?}\n    {processors} # {graphics}"));
            }
        }
    }
    assert!(
        wrong.len() * 10 <= games.len(),
        "{} of {}:\n{}",
        wrong.len(),
        games.len(),
        wrong.join("\n")
    );
}

/// The lines of those games are understood, except the ones that name no model.
#[test]
fn understands_what_the_games_ask() {
    let games: Vec<(String, String, String)> =
        serde_json::from_str(include_str!("requirements.json")).unwrap();
    let silent =
        ["VRAM / DirectX", "NVIDIA & AMD", "Discreet video card", "Video card must be", "256 mb"];
    let named =
        regex_lite::Regex::new(r"(?i)\b(GTX|RTX|RX|HD|R[579]) ?\d{3,4}|Arc™? [AB]\d{3}|Vega \d+")
            .unwrap();
    for (game, processors, graphics) in &games {
        assert!(!cpus(processors).is_empty(), "{game}: {processors}");
        let quiet = graphics.is_empty() || silent.iter().any(|known| graphics.contains(known));
        assert!(
            quiet || gpus(graphics).len() >= named.find_iter(graphics).count().max(1),
            "{game}: {graphics}"
        );
    }
}
