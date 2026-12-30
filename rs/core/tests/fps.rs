//! The measure of a game: what PresentMon writes, and what is said of it.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use optieleven_core::fps::live::{Flow, Rate, live};
use optieleven_core::fps::record::{PROGRAM, Plan, Stage, record};
use optieleven_core::fps::{
    Busy, Drawn, Limit, Load, Measure, Times, Verdict, busy, change, game, limit, load, read, save,
};

const HEAD: &str = "Application,ProcessID,SwapChainAddress,Runtime,MsBetweenPresents,msGPUActive\n";

fn lines(program: &str, process: u32, times: &[f64]) -> String {
    let one = |time: &f64| format!("{program},{process},0x1,DXGI,{time},{}\n", time / 2.0);
    times.iter().map(one).collect()
}

#[test]
fn reads_the_images_of_each_program() {
    // three seconds at 100 images, with one that took much longer
    let mut times = vec![10.0; 299];
    times.push(50.0);
    let text = HEAD.to_string()
        + &lines("dwm.exe", 5, &[16.0; 20])
        + &lines("juego.exe", 77, &times)
        + "juego.exe,77,0x1,DXGI,NaN,1\njuego.exe,77,0x1,DX";
    let all = read(text.as_bytes()).unwrap();
    assert_eq!(all.iter().map(|one| one.process).collect::<Vec<_>>(), [77, 5]);
    let one = &all[0];
    assert_eq!((one.images, one.seconds, one.fps), (300, 3.0, 98.7));
    // the three slowest: 50, 10 and 10
    assert_eq!((one.low, one.gpu), (42.9, Some(50.0)));
    assert_eq!(one.line.len(), 3);
    assert!(read("a,b\n1,2\n".as_bytes()).is_err());
    assert!(read("".as_bytes()).is_err());
}

fn drawn(program: &str, process: u32, images: u32) -> Drawn {
    Drawn { program: program.into(), process, images, ..Drawn::default() }
}

#[test]
fn the_game_is_what_was_in_front() {
    let all = [
        drawn("chrome.exe", 1, 9000),
        drawn("juego.exe", 2, 4000),
        drawn("dwm.exe", 3, 9999),
        drawn("poco.exe", 4, 20),
    ];
    let of = |front: &[(u32, u32)]| {
        let front: BTreeMap<_, _> = front.iter().copied().collect();
        game(&all, &front, 9).map(|one| one.process)
    };
    assert_eq!(of(&[(2, 50), (1, 3)]), Some(2));
    // its window is of another process
    assert_eq!(of(&[(55, 50)]), Some(1));
    // the person stayed here
    assert_eq!(of(&[(9, 50), (2, 3)]), None);
    assert_eq!(of(&[(4, 50)]), None, "too few images to say anything");
}

#[test]
fn says_what_holds_the_game_back() {
    assert_eq!(limit(Some(97.0), 60.0, &[60.0]), Some(Limit::Graphics));
    assert_eq!(limit(Some(50.0), 59.5, &[144.0, 60.0]), Some(Limit::Cap));
    assert_eq!(limit(Some(50.0), 80.0, &[144.0]), Some(Limit::Processor));
    assert_eq!(limit(Some(85.0), 80.0, &[144.0]), Some(Limit::Nothing));
    assert_eq!(limit(None, 80.0, &[]), None);
    assert_eq!(Limit::of(Limit::Cap.id()), Some(Limit::Cap));
}

#[test]
fn says_who_was_using_the_processor() {
    let times = |all: &[(u32, &str, f64)]| -> Times {
        all.iter().map(|(id, name, time)| ((*id, name.to_string()), *time)).collect()
    };
    let before = times(&[(1, "juego.exe", 5.0), (2, "MsMpEng.exe", 100.0), (3, "a.exe", 1.0)]);
    let after = times(&[
        (1, "juego.exe", 300.0),
        (2, "MsMpEng.exe", 124.0),
        (3, "a.exe", 1.1),
        (4, "nuevo.exe", 48.0),
        (5, "OptiEleven.exe", 50.0),
    ]);
    // a minute with eight cores are 480 seconds of processor
    let one = |name: &str, percent| Busy { name: name.into(), percent };
    assert_eq!(
        busy(&before, &after, 60.0, 8, "Juego.exe", 5),
        [one("nuevo.exe", 10.0), one("MsMpEng.exe", 5.0)]
    );
}

#[test]
fn keeps_the_worst_of_each_thing() {
    let mut worst = Load::default();
    worst.add(Load { card: Some((80.0, 8.0)), heat: Some(70), free: Some(4.0) });
    worst.add(Load { card: None, heat: Some(65), free: Some(1.5) });
    worst.add(Load { card: Some((97.0, 8.0)), heat: None, free: None });
    assert_eq!(worst, Load { card: Some((97.0, 8.0)), heat: Some(70), free: Some(1.5) });
}

#[test]
fn compares_with_the_one_before() {
    assert_eq!(change(110.0, 100.0), Some((10.0, Verdict::Better)));
    assert_eq!(change(97.1, 100.0), Some((-2.9, Verdict::Same)));
    assert_eq!(change(97.0, 100.0), Some((-3.0, Verdict::Worse)));
    assert_eq!(change(97.0, 0.0), None);
}

#[test]
fn reads_the_measures_of_2_9_and_keeps_the_new_ones() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("in").join("fps.json");
    assert_eq!(load(&file), []);
    save(&file, &[]).unwrap();
    let old = r#"[{"Time":"2026-12-20T20:00:00","Game":"cs2.exe","Fps":210.4,"Low":98,"Seconds":60.0,"Tweaks":12,"Gpu":98,"Limit":"gpu",
        "Busy":[{"Name":"MsMpEng.exe","Percent":4}],"Vram":null,"VramGb":null,"FreeGb":6.1,"Temp":71},{"Game":"","Fps":1},{"Game":3},
        {"Game":"x.exe","Fps":30,"Low":20,"Limit":"","Busy":[]}]"#;
    std::fs::write(&file, format!("\u{feff}{old}")).unwrap();
    let all = load(&file);
    assert_eq!(all.len(), 2);
    assert_eq!((all[0].fps, all[0].temp, all[0].vram), (210.4, Some(71.0), None));
    save(&file, &all).unwrap();
    assert_eq!(load(&file), all);
    let many = vec![Measure { game: "a".into(), fps: 1.0, ..Measure::default() }; 80];
    save(&file, &many).unwrap();
    assert_eq!(load(&file).len(), 50);
}

#[test]
fn nothing_runs_if_it_is_not_the_one_of_intel() {
    let folder = tempfile::tempdir().unwrap();
    let (program, csv) = (folder.path().join(PROGRAM), folder.path().join("fps.csv"));
    let plan = Plan { wait: 0, record: 1 };
    let ask = || record(&program, &csv, plan, &AtomicBool::new(false), &mut |_, _| panic!("runs"));
    assert!(ask().unwrap_err().message.starts_with("Falta PresentMon"));
    std::fs::write(&program, "another").unwrap();
    assert!(ask().unwrap_err().message.contains("no es el de Intel"));
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn measures_with_the_real_one_and_stops_when_it_is_asked() {
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    let program = Path::new(&std::env::var("RUNNER_TEMP").unwrap()).join(PROGRAM);
    let folder = tempfile::tempdir().unwrap();
    let csv = folder.path().join("fps.csv");
    let mut stages = Vec::new();
    let stop = AtomicBool::new(false);
    let plan = Plan { wait: 1, record: 3 };
    let drawn = record(&program, &csv, plan, &stop, &mut |stage, left| stages.push((stage, left)));
    println!("{drawn:?}");
    drawn.unwrap();
    assert_eq!(stages[0], (Stage::Wait, 1));
    assert!(stages.contains(&(Stage::Record, 2)), "{stages:?}");
    assert!(!csv.exists());

    let start = Instant::now();
    let long = Plan { wait: 1, record: 60 };
    let mut left = |stage, _| {
        stop.store(stage == Stage::Record, std::sync::atomic::Ordering::Relaxed);
    };
    assert_eq!(record(&program, &csv, long, &stop, &mut left).unwrap(), []);
    assert!(start.elapsed().as_secs() < 25);
    // the session of Windows is closed: another one can start
    record(&program, &csv, Plan { wait: 0, record: 1 }, &AtomicBool::new(false), &mut |_, _| {})
        .unwrap();
}

#[test]
fn the_images_of_the_last_second_of_each_program() {
    let mut flow = Flow::default();
    let mut take = |text: &str| text.lines().for_each(|line| flow.take(line));
    // before its first line it does not know the columns
    take("nothing");
    take(HEAD);
    take(&lines("game.exe", 7, &[20.0; 100]));
    // it goes faster now: only the last second counts
    take(&lines("game.exe", 7, &[10.0; 100]));
    take(&lines("chat.exe", 8, &[50.0; 5]));
    take(&lines("dwm.exe", 9, &[5.0; 100]));
    take("game.exe,7,0x1,DXGI,not a number,1\ngame.exe,7,0x1,DXGI,0,1\ngame.exe,7,0x1");
    assert_eq!(flow.now(), [Rate { process: 7, fps: 100.0 }, Rate { process: 8, fps: 20.0 }]);
    // nothing new was drawn
    assert_eq!(flow.now(), []);
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn tells_each_second_with_the_real_one_and_closes_its_session() {
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    let program = Path::new(&std::env::var("RUNNER_TEMP").unwrap()).join(PROGRAM);
    // twice: the second one could not start with the session of the first one open
    for _ in 0..2 {
        let stop = AtomicBool::new(false);
        let start = Instant::now();
        let mut said = 0;
        live(&program, &stop, &mut |all| {
            println!("{all:?}");
            said += 1;
            stop.store(said == 4, std::sync::atomic::Ordering::Relaxed);
        })
        .unwrap();
        assert_eq!(said, 4);
        assert!(start.elapsed().as_secs() < 25);
    }
}
