use optieleven_core::games::requirements::{Needs, clean, read, split};

const MB: u64 = 1 << 20;
const GB: u64 = 1 << 30;

#[test]
fn makes_lines_of_the_html_of_the_store() {
    let html = "<strong>Minimum:</strong><br><ul class=\"bb_ul\"><li><strong>Memory:</strong> 8 GB RAM<br></li><li><strong>OS:</strong> Windows 10</li></ul>";
    assert_eq!(clean(html), "Minimum:\nMemory: 8 GB RAM\nOS: Windows 10");
    assert_eq!(
        clean("Tom&amp;Jerry 8&nbsp;GB &#39;x&#x27; &reg; &unknown;"),
        "Tom&Jerry 8 GB 'x' ® &unknown;"
    );
}

#[test]
fn leaves_out_what_is_not_text() {
    let html = "<SCRIPT type=\"a\">bad</script ><p>Memory: 4 GB</p><style>x{}</style>end<script>never closed";
    assert_eq!(clean(html), "Memory: 4 GB\nend");
    assert_eq!(clean("A\u{7}B<br>C\u{0}D\u{202e}E\u{200b}F"), "A B\nC DEF");
    assert_eq!(clean(""), "");
    assert_eq!(clean("<"), "<");
}

#[test]
fn a_text_that_never_ends_is_cut() {
    assert_eq!(clean(&"a".repeat(5000)).chars().count(), 4000);
    assert_eq!(clean(&"é".repeat(60_000)).chars().count(), 4000);
    // far away, after what is read
    assert!(!clean(&format!("{}<br>Memory: 8 GB", "<b>".repeat(40_000))).contains("Memory"));
}

#[test]
fn separates_the_minimum_from_the_recommended() {
    let both = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(
        split("Minimum:\nMemory: 4 GB\nRecommended:\nMemory: 8 GB"),
        both("Memory: 4 GB", "Memory: 8 GB")
    );
    assert_eq!(
        split("Mínimo\nMemoria: 4 GB\nRecomendado\nMemoria: 8 GB"),
        both("Memoria: 4 GB", "Memoria: 8 GB")
    );
    assert_eq!(split("Requisitos mínimos:\nA\nRecommended System Requirements\nB"), both("A", "B"));
    assert_eq!(split("Minimum: 4 GB RAM\nRecommended: 8 GB RAM"), both("4 GB RAM", "8 GB RAM"));
    assert_eq!(split("Minimum:\nMemory: 8 GB"), both("Memory: 8 GB", ""));
    assert_eq!(split("Memory: 8 GB\nOS: Windows 10"), both("Memory: 8 GB\nOS: Windows 10", ""));
    // a sentence that begins like a title is not one
    assert_eq!(split("Minimum specs may change").0, "Minimum specs may change");
}

#[test]
fn reads_sizes() {
    let ram = |text: &str| read(text).ram;
    assert_eq!(ram("Memory: 8 GB RAM"), Some(8 * GB));
    assert_eq!(ram("Memory: 8GB RAM"), Some(8 * GB));
    assert_eq!(ram("Memoria: 16 GB de memoria"), Some(16 * GB));
    assert_eq!(ram("Memory: 4096 MB RAM"), Some(4 * GB));
    assert_eq!(ram("Memory: 2,048 MB RAM"), Some(2 * GB));
    assert_eq!(ram("Memoria: 1,5 GB"), Some(1536 * MB));
    assert_eq!(ram("Memory: 1.5 GB RAM"), Some(1536 * MB));
    assert_eq!(ram("Memory: 12 GB RAM (16 GB for 4K)"), Some(12 * GB));
    assert_eq!(ram("RAM: 6 GB"), Some(6 * GB));
    assert_eq!(ram("Memory: a lot"), None);
    assert_eq!(ram("Memory: 99999999999999999999 TB"), None);

    let disk = |text: &str| read(text).disk;
    assert_eq!(disk("Storage: 50 GB available space"), Some(50 * GB));
    assert_eq!(disk("Almacenamiento: 50 GB de espacio disponible"), Some(50 * GB));
    assert_eq!(disk("Hard Drive: 1 TB available space"), Some(1024 * GB));
    assert_eq!(disk("Espacio en disco: 500 MB"), Some(500 * MB));
    assert_eq!(disk("Storage: 40 SSD GB available space"), Some(40 * GB));
}

#[test]
fn reads_the_video_memory_and_not_the_name_of_the_card() {
    let vram = |text: &str| read(text).vram;
    assert_eq!(vram("Graphics: AMD Radeon RX 6600, 6 GB VRAM"), Some(6 * GB));
    assert_eq!(vram("VRAM: 2048 MB"), Some(2 * GB));
    assert_eq!(vram("Graphics: Card A / Card B (3GB+ of VRAM)"), Some(3 * GB));
    assert_eq!(vram("Graphics: Card A\nAdditional Notes: VRAM 5 GB"), Some(5 * GB));
    assert_eq!(vram("Graphics: 512 MB video memory"), Some(512 * MB));
    assert_eq!(
        vram("Graphics: 512 MB"),
        Some(512 * MB),
        "nothing but a size: it is the one of the card"
    );
    assert_eq!(vram("Graphics: NVIDIA GeForce GTX 1060 6GB"), None);
    let note = read("Additional Notes: SSD required\nGraphics: Card A 4GB");
    assert_eq!((note.disk, note.vram), (None, None));
}

#[test]
fn reads_the_oldest_windows() {
    let windows = |text: &str| read(text).windows;
    assert_eq!(windows("OS: Windows 10 64-bit"), Some(10));
    assert_eq!(windows("OS: Windows 10/11 (64 bits)"), Some(10));
    assert_eq!(windows("OS *: Windows® 7/8/10"), Some(7));
    assert_eq!(windows("OS: Windows 11"), Some(11));
    assert_eq!(windows("Sistema operativo: Windows 8.1"), Some(8));
    assert_eq!(windows("SO: Windows Vista"), Some(6));
    assert_eq!(windows("OS: Windows XP"), Some(5));
    assert_eq!(windows("OS: 64-bit Windows 10 (Build 19041)"), Some(10));
    assert_eq!(windows("OS: Windows 10 version 1909, build 18363.1350"), Some(10));
}

#[test]
fn reads_a_paragraph_without_names() {
    let needs = read("Necesitas Windows 10, 8 GB de RAM y 30 GB de espacio disponible.");
    assert_eq!((needs.ram, needs.disk, needs.windows), (Some(8 * GB), Some(30 * GB), Some(10)));
    let needs = read("Con 2 GB de memoria de vídeo basta");
    assert_eq!((needs.ram, needs.vram), (None, Some(2 * GB)));
    assert_eq!(read(""), Needs::default());
    assert_eq!(read("Hola mundo"), Needs::default());
}

#[test]
fn reads_the_names_of_the_parts() {
    let needs = read("Processor: Intel Core i5-4460\nGraphics: GTX 760\nProcessor: another");
    assert_eq!(needs.cpu.as_deref(), Some("Intel Core i5-4460"));
    assert_eq!(needs.gpu.as_deref(), Some("GTX 760"));
    let needs = read("Procesador: Ryzen 5 1600\nTarjeta gráfica: RX 580");
    assert_eq!(
        (needs.cpu.as_deref(), needs.gpu.as_deref()),
        (Some("Ryzen 5 1600"), Some("RX 580"))
    );
    assert_eq!(read(&format!("Processor: {}", "é".repeat(500))).cpu.unwrap().chars().count(), 200);
}

#[test]
fn does_not_mix_two_lines() {
    assert_eq!(read("RAM 4 GB\nVRAM 6 GB").vram, Some(6 * GB));
    assert_eq!(read("Needs 4 GB\nVRAM").vram, None);
    assert_eq!(read("8 GB+ RAM").ram, Some(8 * GB));
    assert_eq!(read("You need 8 GB of RAM.").ram, Some(8 * GB));
}

#[test]
fn an_endless_text_takes_no_time() {
    let start = std::time::Instant::now();
    for text in ["<", "<script>", "<style>a", "&", "&amp", "< br", "1 ", "Windows 7/"] {
        read(&clean(&text.repeat(250_000)));
    }
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
}
