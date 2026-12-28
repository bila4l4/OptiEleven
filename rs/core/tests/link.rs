//! What the window and the administrator program say to each other.

use std::io::{BufReader, ErrorKind};

use optieleven_core::link::{Event, Request, is_pipe_name, new_pipe_name, receive, send};

fn there_and_back<T>(message: &T) -> T
where
    T: serde::Serialize + serde::de::DeserializeOwned,
{
    let mut line = Vec::new();
    send(&mut line, message).unwrap();
    assert_eq!(line.iter().filter(|b| **b == b'\n').count(), 1, "one message, one line");
    receive(&mut BufReader::new(&line[..])).unwrap().unwrap()
}

fn read(text: &str) -> std::io::Result<Option<Request>> {
    receive(&mut BufReader::new(text.as_bytes()))
}

#[test]
fn every_message_goes_and_comes_back() {
    let ids = vec!["ui-ext".to_string(), "con\nsalto".to_string()];
    for request in
        [Request::Apply { ids: ids.clone() }, Request::Undo { ids }, Request::GoOnWithoutPoint]
    {
        assert_eq!(there_and_back(&request), request);
    }
    for event in [
        Event::Ready { version: "3.0.0".into(), note: Some("Ojo".into()) },
        Event::CannotStart { why: "No".into() },
        Event::Point,
        Event::NoPoint { why: "Apagada".into() },
        Event::Step { id: "ui-ext".into() },
        Event::Done { id: "ui-ext".into(), state: Some(true), error: None, reboot: false },
        Event::Done { id: "ui-ext".into(), state: None, error: Some("No".into()), reboot: true },
        Event::End,
    ] {
        assert_eq!(there_and_back(&event), event);
    }
}

#[test]
fn the_end_of_the_pipe_is_not_an_error() {
    assert_eq!(read("").unwrap(), None);
}

#[test]
fn what_is_not_in_the_list_is_refused() {
    for text in [
        r#"{"do":"run","path":"C:\\x.exe"}"#,
        r#"{"do":"apply","ids":["a"],"path":"C:\\x.exe"}"#,
        r#"{"do":"apply"}"#,
        r#"["apply"]"#,
        "hola",
    ] {
        let error = read(&format!("{text}\n")).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidData, "{text}");
    }
}

#[test]
fn a_cut_line_is_refused() {
    assert!(read(r#"{"do":"apply","ids":["a"]}"#).is_err(), "it ended before the end of the line");
}

#[test]
fn a_line_without_end_does_not_fill_the_memory() {
    let long = format!(r#"{{"do":"apply","ids":["{}"]}}"#, "a".repeat(70_000));
    assert_eq!(read(&format!("{long}\n")).unwrap_err().kind(), ErrorKind::InvalidData);
}

#[test]
fn the_name_of_the_pipe() {
    let name = new_pipe_name();
    assert!(is_pipe_name(&name), "{name}");
    assert_ne!(name, new_pipe_name());
    let good = "OptiEleven-0123456789abcdef0123456789abcdef";
    assert!(is_pipe_name(good));
    for bad in [
        "",
        &good[..good.len() - 1],
        &format!("{good}0"),
        &good.to_uppercase(),
        r"..\OptiEleven-0123456789abcdef0123456789abcdef",
        r"\\server\pipe\OptiEleven-0123456789abcdef0123456789abcdef",
        "OptiEleven-0123456789abcdef0123456789abcde/",
        "OptiEleven-0123456789abcdef0123456789abcde\0",
    ] {
        assert!(!is_pipe_name(bad), "{bad}");
    }
}
