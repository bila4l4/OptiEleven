use optieleven_core::games::answer::{Answer, Asks, Part, Pc, Quality, answer};
use optieleven_core::games::requirements::read;

const GB: u64 = 1 << 30;

fn pc(gpu: &str, vram: u64, cpu: &str, ram: u64) -> Pc {
    Pc { gpu: gpu.into(), vram: Some(vram * GB), cpu: cpu.into(), ram: ram * GB, windows: 11 }
}

fn asks(min: &str, rec: &str) -> Asks {
    Asks { min: read(min), rec: (!rec.is_empty()).then(|| read(rec)) }
}

fn with_card(gpu: &str, asks: &Asks) -> Answer {
    answer(&pc(gpu, 8, "Intel Core i9-13900K", 32), asks)
}

fn cyberpunk() -> Asks {
    asks(
        "OS: Windows 10\nProcessor: Core i7-6700 or Ryzen 5 1600\nMemory: 12 GB RAM\nGraphics: GeForce GTX 1060 6GB or Radeon RX 580 8GB or Arc A380\nStorage: 70 GB available space",
        "OS: Windows 10\nProcessor: Core i7-12700 or Ryzen 7 7800X3D\nMemory: 16 GB RAM\nGraphics: GeForce RTX 2060 SUPER or Radeon RX 5700 XT or Arc A770\nStorage: 70 GB available space",
    )
}

#[test]
fn the_card_says_the_quality() {
    let game = cyberpunk();
    let quality = |card: &str| with_card(card, &game).quality;
    assert_eq!(quality("NVIDIA GeForce GTX 1050"), Some(Quality::NotEnough));
    assert_eq!(quality("NVIDIA GeForce GTX 1060 6GB"), Some(Quality::Low));
    assert_eq!(quality("NVIDIA GeForce GTX 1660 SUPER"), Some(Quality::Medium));
    assert_eq!(quality("NVIDIA GeForce RTX 2060 SUPER"), Some(Quality::High));
    assert_eq!(quality("NVIDIA GeForce RTX 4070"), Some(Quality::VeryHigh));
    assert_eq!(with_card("NVIDIA GeForce GTX 1050", &game).limit, Some(Part::Gpu));
    assert_eq!(with_card("NVIDIA GeForce RTX 4070", &game).limit, None);
}

#[test]
fn compares_with_the_part_of_the_same_brand() {
    let game = asks("Graphics: GeForce GTX 1060 / Arc A380", "");
    // the studio says that this one is enough
    assert_eq!(with_card("Intel(R) Arc(TM) A380 Graphics", &game).quality, Some(Quality::Low));
    // none of its brand: the lowest
    assert_eq!(with_card("AMD Radeon RX 6500 XT", &game).quality, Some(Quality::Low));
}

#[test]
fn the_lowest_part_decides() {
    let game = cyberpunk();
    let good = "NVIDIA GeForce RTX 4070";
    let slow = answer(&pc(good, 12, "Intel(R) Core(TM) i5-2500K CPU @ 3.30GHz", 32), &game);
    assert_eq!((slow.quality, slow.limit), (Some(Quality::NotEnough), Some(Part::Cpu)));
    let middle = answer(&pc(good, 12, "Intel(R) Core(TM) i7-6700 CPU @ 3.40GHz", 32), &game);
    assert_eq!((middle.quality, middle.limit), (Some(Quality::Medium), Some(Part::Cpu)));
    let ram = answer(&pc(good, 12, "Intel Core i9-13900K", 8), &game);
    assert_eq!((ram.quality, ram.limit), (Some(Quality::NotEnough), Some(Part::Ram)));
    let ram = answer(&pc(good, 12, "Intel Core i9-13900K", 12), &game);
    assert_eq!((ram.quality, ram.limit), (Some(Quality::Medium), Some(Part::Ram)));
    // Windows always sees a little less than what is sold
    let sold = Pc { ram: 157 * GB / 10, ..pc(good, 12, "Intel Core i9-13900K", 0) };
    assert_eq!(answer(&sold, &game).quality, Some(Quality::VeryHigh));
    // two at the same level: the card goes first
    let both = answer(&pc("NVIDIA GeForce GTX 1050", 2, "Intel Core i5-2500K", 32), &game);
    assert_eq!(both.limit, Some(Part::Gpu));
}

#[test]
fn an_older_windows_is_not_enough() {
    let game = asks("OS: Windows 11\nGraphics: GTX 1060", "");
    let old = Pc { windows: 10, ..pc("NVIDIA GeForce RTX 4070", 12, "Intel Core i9-13900K", 32) };
    assert_eq!(
        (answer(&old, &game).quality, answer(&old, &game).limit),
        (Some(Quality::NotEnough), Some(Part::Windows))
    );
    assert!(with_card("NVIDIA GeForce RTX 4070", &game).quality > Some(Quality::NotEnough));
}

#[test]
fn little_video_memory_leaves_the_quality_low() {
    let game = asks("Graphics: GTX 1060\nAdditional Notes: VRAM 6 GB", "Graphics: RTX 2060");
    let card =
        |vram| answer(&pc("NVIDIA GeForce RTX 3060", vram, "Intel Core i9-13900K", 32), &game);
    assert_eq!(card(4).quality, Some(Quality::Low));
    assert_eq!(card(12).quality, Some(Quality::High));
    // the graphics inside a processor take it from the memory of the PC
    let game = asks("Graphics: Radeon Vega 8, 2 GB VRAM", "Graphics: Radeon Vega 8");
    let inside =
        Pc { vram: Some(GB / 2), ..pc("AMD Radeon 780M Graphics", 0, "AMD Ryzen 7 7840U", 16) };
    assert_eq!(answer(&inside, &game).quality, Some(Quality::VeryHigh));
}

#[test]
fn without_a_recommended_it_uses_the_minimum() {
    let game = asks("Graphics: GTX 1060", "");
    let quality = |card: &str| with_card(card, &game).quality;
    assert_eq!(quality("GTX 1060"), Some(Quality::Low));
    assert_eq!(quality("GTX 1080"), Some(Quality::Medium));
    assert_eq!(quality("RTX 3070"), Some(Quality::High));
    assert_eq!(quality("RTX 3090"), Some(Quality::VeryHigh));
}

#[test]
fn a_game_that_only_asks_for_video_memory() {
    let game = asks(
        "Processor: Intel Core i5 750\nMemory: 8 GB\nGraphics: Video card must be 1 GB or more and DirectX 11",
        "",
    );
    assert_eq!(with_card("NVIDIA GeForce GTX 1060 6GB", &game).quality, Some(Quality::VeryHigh));
    // it has the memory of the whole PC, but it is not a fast one
    let inside = answer(
        &pc("AMD Radeon(TM) Graphics", 0, "AMD Ryzen 5 PRO 6650U with Radeon Graphics", 16),
        &game,
    );
    assert_eq!(inside.quality, Some(Quality::Medium));
}

#[test]
fn does_not_invent_what_it_does_not_know() {
    let game = cyberpunk();
    let unknown = with_card("Card of tomorrow", &game);
    assert_eq!((unknown.quality, unknown.limit), (None, None));
    assert_eq!(unknown.unknown, [Part::Gpu]);
    // but what is missing for sure is said
    let small = answer(&pc("Card of tomorrow", 8, "Intel Core i9-13900K", 4), &game);
    assert_eq!((small.quality, small.limit), (Some(Quality::NotEnough), Some(Part::Ram)));
    // without the processor there is an answer, that says so
    let chip = answer(&pc("NVIDIA GeForce RTX 4070", 12, "Processor of tomorrow", 32), &game);
    assert_eq!(chip.quality, Some(Quality::VeryHigh));
    assert_eq!(chip.unknown, [Part::Cpu]);
    // a game that asks for a card that nobody understands
    let strange =
        with_card("NVIDIA GeForce RTX 4070", &asks("Memory: 4 GB\nGraphics: a good one", ""));
    assert_eq!((strange.quality, strange.unknown.as_slice()), (None, [Part::Gpu].as_slice()));
    assert_eq!(answer(&pc("", 0, "", 0), &Asks::default()).quality, None);
}

#[test]
fn a_game_that_asks_for_no_card() {
    let game = asks(
        "OS: Windows 7\nProcessor: 2.0 Ghz\nMemory: 2.5 GB",
        "Processor: Dual Core 3.0 Ghz\nMemory: 4 GB",
    );
    let answer = with_card("Card of tomorrow", &game);
    assert_eq!((answer.quality, answer.unknown.len()), (Some(Quality::VeryHigh), 0));
}

#[test]
fn says_how_far_each_part_is() {
    let answer = with_card("NVIDIA GeForce RTX 2060 SUPER", &cyberpunk());
    let parts: Vec<Part> = answer.lines.iter().map(|line| line.part).collect();
    assert_eq!(parts, [Part::Gpu, Part::Cpu, Part::Ram]);
    let card = &answer.lines[0];
    assert_eq!((card.mine, card.min, card.rec), (Some(175.0), Some(100.0), Some(175.0)));
    assert_eq!(card.cap, Some(Quality::High));
    assert_eq!(answer.disk, Some(70 * GB));
}
