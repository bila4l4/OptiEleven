//! What is sent to the AI, and what is taken from its answer.

use optieleven_core::check::ai::{self, Answer, INSTRUCTIONS, Left, Model, Trouble};
use optieleven_core::check::facts::*;
use optieleven_core::check::rules::{Report, report};
use optieleven_core::words::Words;
use serde_json::{Value, json};

fn facts() -> Facts {
    Facts {
        shape: Some(Shape::Tower),
        windows: Some(Version { build: 26200, name: "25H2".into(), of_people: true, today: 20816 }),
        cpu: Some("AMD Ryzen 7 7800X3D".into()),
        ram: Some(Ram { bytes: 32 * GB, sticks: Vec::new() }),
        disks: Some(vec![Disk {
            number: 0,
            name: "Example SSD".into(),
            health: Health::Failing,
            hard: false,
            size: 1000 * GB,
            volumes: vec![Volume { letter: 'C', free: 300 * GB, size: 1000 * GB }],
            windows: true,
        }]),
        crashes: Some(Crashes {
            programs: vec![("Game of María.exe".into(), 5)],
            ..Default::default()
        }),
        startup: Some(vec![Startup { from: From::User, name: "Steam".into(), gone: false }]),
        odd: Some(vec![Odd {
            path: r"C:\Users\María\Downloads\invoice.pdf.exe".into(),
            why: OddWhy::Hides,
        }]),
        ..Facts::default()
    }
}

fn sent(question: &str) -> Value {
    let facts = facts();
    let private = ["María".to_string(), "DESKTOP-1".into(), String::new(), "x".into()];
    let text = ai::sent(&report(&facts), &facts, &Words::new("es"), question, &private);
    serde_json::from_str(&text).unwrap()
}

#[test]
fn sends_the_report_and_what_the_pc_has() {
    let sent = sent("  ¿Por qué va lento?  ");
    assert_eq!(
        (&sent["language"], &sent["question"]),
        (&"es".into(), &"¿Por qué va lento?".into())
    );
    assert_eq!(sent["pc"]["cpu"], "AMD Ryzen 7 7800X3D");
    assert_eq!(sent["pc"]["memory_gb"], 32);
    assert_eq!(sent["pc"]["starts_with_windows"], json!(["Steam"]));
    let disk = &sent["points"][0];
    assert_eq!(disk["key"], "disk-0");
    assert_eq!((&disk["level"], &disk["part"]), (&"risk".into(), &"disk".into()));
    assert_eq!(disk["title"], "El disco C: está fallando");
    assert_eq!(disk["text"], "Lo avisa el propio disco.");
}

#[test]
fn no_name_of_the_person_or_folder_goes_out() {
    let sent = sent("Soy maría, mi pc es DESKTOP-1. Mariana no.");
    assert_eq!(sent["question"], "Soy ***, mi pc es ***. Mariana no.");
    let text = sent.to_string();
    assert!(text.contains("invoice.pdf.exe") && text.contains("Game of ***.exe"), "{text}");
    for private in ["María", "Users", "Downloads"] {
        assert!(!text.contains(private), "{private}: {text}");
    }
}

#[test]
fn a_question_too_long_is_cut() {
    let sent = sent(&"á".repeat(2000));
    assert_eq!(sent["question"].as_str().unwrap().chars().count(), ai::QUESTION_MOST);
}

/// The server does not take more than this.
#[test]
fn it_is_never_too_big() {
    let long = "\u{202e}ñ".repeat(300);
    let mut facts = facts();
    let one = |n| Startup { from: From::User, name: format!("{n}{long}"), gone: true };
    facts.startup = Some((0..500).map(one).collect());
    facts.crashes.as_mut().unwrap().programs =
        (0..500).map(|n| (format!("{n}{long}"), 9)).collect();
    facts.odd =
        Some((0..500).map(|_| Odd { path: long.clone().into(), why: OddWhy::Runs }).collect());
    let screen = Screen {
        main: false,
        width: 1,
        height: 1,
        hz: 60,
        best: 200,
        card: long.clone(),
        own_card: true,
    };
    facts.screens = Some(vec![screen; 100]);
    facts.disks = Some(vec![facts.disks.as_ref().unwrap()[0].clone(); 100]);
    let text = ai::sent(&report(&facts), &facts, &Words::new("ar"), &"ع".repeat(900), &[]);
    assert!(text.len() <= ai::SENT_MOST, "{}", text.len());
    let sent: Value = serde_json::from_str(&text).unwrap();
    assert!(sent["points"].as_array().unwrap().len() <= ai::POINTS_MOST);
    assert!(!text.contains('\u{202e}'));
}

fn answer(text: &Value) -> Option<Answer> {
    ai::answer(&text.to_string(), &report(&facts()))
}

#[test]
fn takes_only_points_that_exist() {
    let points = json!([
        {"key": "odd-1", "why": "Primero esto."},
        {"key": "made-up", "why": "x"},
        {"key": "odd-1", "why": "again"},
        {"key": "disk-0", "why": 5},
        {"key": "app-1", "why": "Y esto."},
    ]);
    let found = answer(&json!({"summary": " Va mal. ", "answer": "", "points": points})).unwrap();
    assert_eq!(found.summary, "Va mal.");
    let order: Vec<_> = found.order.iter().map(|(key, why)| (key.as_str(), why.as_str())).collect();
    assert_eq!(order, [("odd-1", "Primero esto."), ("disk-0", ""), ("app-1", "Y esto.")]);
}

#[test]
fn another_shape_is_no_answer() {
    for wrong in [
        json!(null),
        json!([]),
        json!({"answer": "x"}),
        json!({"summary": 5}),
        json!({"summary": "  "}),
    ] {
        assert_eq!(answer(&wrong), None, "{wrong}");
    }
    let report = Report::default();
    for wrong in ["", "Hola", r#"{"summary": "Va bi"#] {
        assert_eq!(ai::answer(wrong, &report), None, "{wrong}");
    }
    // without the other two it is still one
    assert!(answer(&json!({"summary": "Bien."})).is_some());
}

#[test]
fn its_text_cannot_turn_the_window_around() {
    let text = format!("a\u{202e}b\u{0}c\n\n\nd{}", "e".repeat(9000));
    let found = answer(&json!({"summary": text, "answer": text})).unwrap();
    assert!(found.summary.starts_with("abc\nde") && found.summary.chars().count() < 2000);
    assert!(found.answer.chars().count() < 3000);
}

#[test]
fn the_question_to_claude() {
    let body: Value = serde_json::from_str(&ai::claude_body(Model::Opus, "{}")).unwrap();
    assert_eq!(body["model"], "claude-opus-5-6");
    assert_eq!(body["system"], INSTRUCTIONS);
    assert_eq!(body["messages"], json!([{"role": "user", "content": "{}"}]));
    assert_eq!(body["output_config"]["format"]["type"], "json_schema");
    assert_eq!(body["fallbacks"], "default");
    assert_eq!((&body["temperature"], &body["thinking"]), (&Value::Null, &Value::Null));
    let body: Value = serde_json::from_str(&ai::claude_body(Model::Haiku, "{}")).unwrap();
    assert_eq!((&body["model"], &body["fallbacks"]), (&"claude-haiku-5-5".into(), &Value::Null));
}

#[test]
fn what_claude_answers() {
    let good = json!({"stop_reason": "end_turn", "content": [
        {"type": "thinking", "thinking": "", "signature": "x"}, {"type": "text", "text": "{}"}]});
    assert_eq!(ai::claude_reply(200, &good.to_string()), Ok("{}".into()));
    let stop = |why: &str| {
        json!({"stop_reason": why, "content": [{"type": "text", "text": "{"}]}).to_string()
    };
    let error =
        |text: &str| json!({"type": "error", "error": {"type": "x", "message": text}}).to_string();
    let cases = [
        (200, stop("refusal"), Trouble::Refused),
        (200, stop("max_tokens"), Trouble::Strange),
        (200, stop("schema_enforcement_failed"), Trouble::Strange),
        (200, "<html>".into(), Trouble::Strange),
        (200, json!({"stop_reason": "end_turn", "content": []}).to_string(), Trouble::Strange),
        (401, error("invalid x-api-key"), Trouble::Key),
        (403, error("not allowed"), Trouble::Key),
        (400, error("Your credit balance is too low to access the API"), Trouble::Credit),
        (400, error("other"), Trouble::Strange),
        (407, String::new(), Trouble::Proxy),
        (429, error("rate"), Trouble::Busy),
        (529, error("overloaded"), Trouble::Busy),
        (500, error("x"), Trouble::Down),
    ];
    for (status, text, trouble) in cases {
        assert_eq!(ai::claude_reply(status, &text), Err(trouble), "{status} {text}");
    }
}

#[test]
fn what_our_server_answers() {
    let good = json!({"answer": {"summary": "Bien."}, "left": {"reports": 1, "questions": 10}});
    let (text, left) = ai::our_reply(200, &good.to_string()).unwrap();
    assert_eq!(text, r#"{"summary":"Bien."}"#);
    assert_eq!(left, Left { reports: 1, questions: 10 });
    let error =
        |code: &str, text: &str| json!({"error": {"code": code, "message": text}}).to_string();
    let cases = [
        (429, error("TooManyRequestsError", "yours"), Trouble::Yours),
        (429, error("TooManyRequestsError", "day"), Trouble::Everybody),
        (503, error("TransientError", "x"), Trouble::Down),
        (400, error("InvalidArgumentError", "x"), Trouble::Strange),
        // the page of a hotel
        (200, "<html>".into(), Trouble::Strange),
        (429, "<html>".into(), Trouble::Busy),
        (407, String::new(), Trouble::Proxy),
    ];
    for (status, text, trouble) in cases {
        assert_eq!(ai::our_reply(status, &text), Err(trouble), "{status} {text}");
    }
}

/// People get the same with their key and without it.
#[test]
fn the_server_says_the_same_to_its_model() {
    let server = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/instructions.js");
    let text = std::fs::read_to_string(server).unwrap().replace("\r\n", "\n");
    let inside = text.split('`').nth(1).unwrap();
    assert_eq!(inside, INSTRUCTIONS);
}

#[test]
fn only_what_looks_like_a_key_of_claude_is_one() {
    let good = format!("sk-ant-api03-{}", "aB3_-".repeat(18));
    assert!(ai::is_claude_key(&good));
    for wrong in [
        "",
        "sk-ant-",
        "sk-ant-abc",
        &good[1..],
        &format!("{good}\r\nX: y"),
        &format!("{good} "),
        &"a".repeat(100),
    ] {
        assert!(!ai::is_claude_key(wrong), "{wrong}");
    }
}
