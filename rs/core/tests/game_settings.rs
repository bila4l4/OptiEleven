use std::path::Path;

use optieleven_core::fake::FakeSystem;
use optieleven_core::games::pc::{Adapter, choose};
use optieleven_core::games::settings::*;
use optieleven_core::system::{Kind, System};

const GAME: &str = r"D:\Games\Witcher 3\witcher3.exe";

#[test]
fn the_rest_of_the_graphics_value_stays() {
    let on = |now| gpu_value(now, true, None);
    assert_eq!(on("").as_deref(), Some("GpuPreference=2;"));
    assert_eq!(
        on("SwapEffectUpgradeEnable=1;GpuPreference=1;").as_deref(),
        Some("GpuPreference=2;SwapEffectUpgradeEnable=1;")
    );
    assert_eq!(gpu_value("GpuPreference=2;", false, None), None);
    assert_eq!(gpu_value("GpuPreference=2;A=1;", false, None).as_deref(), Some("A=1;"));
    // what the person had chosen in Windows comes back
    assert_eq!(
        gpu_value("GpuPreference=2;A=1;", false, Some("GpuPreference=1;")).as_deref(),
        Some("GpuPreference=1;A=1;")
    );
    assert_eq!(gpu_value("GpuPreference=2;", false, Some("anything")), None);
    assert_eq!(gpu_before("A=1;GpuPreference=1;").as_deref(), Some("GpuPreference=1;"));
    assert_eq!(gpu_before("GpuPreference=2;"), None);
    // nothing is kept too: an older choice must not come back in its place
    assert_eq!(gpu_before("A=1;").as_deref(), Some(""));
}

#[test]
fn the_rest_of_the_compatibility_value_stays() {
    assert_eq!(screen_value("", true).as_deref(), Some("~ DISABLEDXMAXIMIZEDWINDOWEDMODE"));
    assert_eq!(
        screen_value("~ HIGHDPIAWARE", true).as_deref(),
        Some("~ HIGHDPIAWARE DISABLEDXMAXIMIZEDWINDOWEDMODE")
    );
    assert_eq!(
        screen_value("~ DISABLEDXMAXIMIZEDWINDOWEDMODE HIGHDPIAWARE", false).as_deref(),
        Some("~ HIGHDPIAWARE")
    );
    assert_eq!(screen_value("~ DISABLEDXMAXIMIZEDWINDOWEDMODE", false), None);
}

#[test]
fn writes_and_puts_back_in_the_registry() {
    let mut sys = FakeSystem::default();
    let exe = Path::new(GAME);
    let key = r"HKCU:\Software\Microsoft\DirectX\UserGpuPreferences";
    sys.set_reg(key, GAME, &"GpuPreference=1;".into(), Kind::String).unwrap();
    assert_eq!(
        read(&sys, exe),
        OfGame { gpu: Some(false), screen: Some(false), priority: Some(false) }
    );
    let before = set(&mut sys, exe, Setting::Gpu, true, None).unwrap();
    assert_eq!(before.as_deref(), Some("GpuPreference=1;"));
    set(&mut sys, exe, Setting::Screen, true, None).unwrap();
    assert_eq!(
        read(&sys, exe),
        OfGame { gpu: Some(true), screen: Some(true), priority: Some(false) }
    );
    set(&mut sys, exe, Setting::Gpu, false, before.as_deref()).unwrap();
    set(&mut sys, exe, Setting::Screen, false, None).unwrap();
    assert_eq!(sys.reg(key, GAME).unwrap().value, "GpuPreference=1;");
    assert!(
        !sys.reg(r"HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers", GAME)
            .unwrap()
            .exists
    );
}

#[test]
fn the_priority_goes_only_by_the_name_of_a_program() {
    let t = priority("witcher3.exe").unwrap();
    assert_eq!(t.id, "game-priority|witcher3.exe");
    assert_eq!(t.actions.reg.len(), 1);
    assert_eq!(
        t.actions.reg[0].path,
        r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\witcher3.exe\PerfOptions"
    );
    assert!(t.reversible && !t.per_user && !t.reboot);
    // the same program, however it is written
    assert_eq!(priority("Witcher3.EXE").unwrap().id, t.id);
    for wrong in [
        "",
        ".exe",
        "..exe",
        r"..\a.exe",
        r"a\b.exe",
        "a/b.exe",
        "*.exe",
        "a?.exe",
        "c:a.exe",
        "a.exe ",
        " a.exe",
        "a.dll",
        "a",
        "a\u{1}.exe",
        "a.exe\n",
        "\"a\".exe",
        &format!("{}.exe", "a".repeat(300)),
    ] {
        assert!(priority(wrong).is_none(), "{wrong:?}");
    }
}

#[test]
fn knows_the_programs_of_windows() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir(folder.path().join("System32")).unwrap();
    std::fs::write(folder.path().join("System32/lsass.exe"), "").unwrap();
    std::fs::write(folder.path().join("explorer.exe"), "").unwrap();
    for name in ["lsass.exe", "LSASS.EXE", "explorer.exe"] {
        assert!(is_of_windows(name, folder.path()), "{name}");
    }
    assert!(!is_of_windows("witcher3.exe", folder.path()));
}

#[test]
fn chooses_the_card_that_plays() {
    const GB: u64 = 1 << 30;
    let card = |name: &str, vendor, vram| Adapter { name: name.into(), vendor, vram };
    let inside = card("AMD Radeon(TM) Graphics", 0x1002, 8 * GB);
    let discrete = card("NVIDIA GeForce RTX 4060 Laptop GPU", 0x10de, 8 * GB);
    let software = card("Microsoft Basic Render Driver", 0x1414, 0);
    let list = [software.clone(), inside.clone(), discrete.clone()];
    assert_eq!(choose(&list), Some(&discrete));
    assert_eq!(choose(&[software.clone(), inside.clone()]), Some(&inside));
    assert_eq!(choose(&[software]), None);
    // a card that is not known, with memory of its own, against the one inside the processor
    let new = card("NVIDIA GeForce RTX 9999", 0x10de, 32 * GB);
    assert_eq!(choose(&[inside, new.clone()]), Some(&new));
}

/// Only reads. Every PC of a person has a processor, memory and Windows 10 or 11.
#[test]
fn reads_this_pc() {
    let pc = optieleven_core::games::pc::read();
    assert!(!pc.cpu.is_empty() && pc.ram > 1 << 30, "{pc:?}");
    assert!([10, 11].contains(&pc.windows), "{pc:?}");
}
