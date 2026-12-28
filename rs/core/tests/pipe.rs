//! The pipe between the window and the administrator program, with both ends in this program.

use std::io::{BufReader, Read, Write};
use std::thread;
use std::time::{Duration, Instant};

use optieleven_core::link::{Request, new_pipe_name, receive, send};
use optieleven_core::pipe::{Connection, Listener, connect, this_account};

const SOON: Duration = Duration::from_secs(5);

fn both_ends() -> (Connection, Connection) {
    let name = new_pipe_name();
    let listener = Listener::new(&name).unwrap();
    let there = thread::spawn(move || connect(&name).unwrap());
    (listener.wait(SOON).unwrap(), there.join().unwrap())
}

#[test]
fn a_message_crosses_each_way() {
    let (window, admin) = both_ends();
    let (from_admin, mut to_admin) = window.split();
    let (from_window, mut to_window) = admin.split();
    let request = Request::Apply { ids: vec!["ui-ext".into()] };
    send(&mut to_admin, &request).unwrap();
    assert_eq!(receive(&mut BufReader::new(from_window)).unwrap(), Some(request.clone()));
    send(&mut to_window, &request).unwrap();
    assert_eq!(receive(&mut BufReader::new(from_admin)).unwrap(), Some(request));
}

#[test]
fn one_side_can_write_while_it_waits_to_read() {
    let (window, admin) = both_ends();
    let (mut from_admin, mut to_admin) = window.split();
    let reading = thread::spawn(move || {
        let mut got = [0; 2];
        from_admin.read_exact(&mut got).unwrap();
        got
    });
    thread::sleep(Duration::from_millis(100));
    let (mut from_window, mut to_window) = admin.split();
    to_admin.write_all(b"hi").unwrap();
    let mut got = [0; 2];
    from_window.read_exact(&mut got).unwrap();
    to_window.write_all(&got).unwrap();
    assert_eq!(&reading.join().unwrap(), b"hi");
}

#[test]
fn more_than_the_pipe_holds_arrives_whole() {
    let (window, admin) = both_ends();
    let (_, mut out) = window.split();
    let (mut into, _keep) = admin.split();
    let sent: Vec<u8> = (0..300_000_u32).map(|i| i as u8).collect();
    let copy = sent.clone();
    let writing = thread::spawn(move || out.write_all(&copy).unwrap());
    let mut got = vec![0; sent.len()];
    into.read_exact(&mut got).unwrap();
    writing.join().unwrap();
    assert!(got == sent);
}

#[test]
fn it_knows_who_is_on_the_other_side() {
    let (window, admin) = both_ends();
    let me = std::env::current_exe().unwrap();
    for end in [&window, &admin] {
        assert!(end.program().unwrap().as_os_str().eq_ignore_ascii_case(&me));
        assert_eq!(end.account().unwrap(), this_account().unwrap());
    }
}

#[test]
fn nobody_else_can_have_the_same_name() {
    let name = new_pipe_name();
    let _first = Listener::new(&name).unwrap();
    assert!(Listener::new(&name).is_err());
}

#[test]
fn only_a_name_of_ours() {
    for name in ["", "other", r"..\OptiEleven-0123456789abcdef0123456789abcdef"] {
        assert!(Listener::new(name).is_err(), "{name}");
        assert!(connect(name).is_err(), "{name}");
    }
}

#[test]
fn it_does_not_wait_for_ever() {
    let start = Instant::now();
    assert!(Listener::new(&new_pipe_name()).unwrap().wait(Duration::from_millis(200)).is_err());
    assert!(start.elapsed() < SOON);
}

#[test]
fn reading_ends_when_the_other_side_goes() {
    let (window, admin) = both_ends();
    let (mut from_admin, mut to_admin) = window.split();
    let reading = thread::spawn(move || {
        let mut rest = Vec::new();
        from_admin.read_to_end(&mut rest).map(|_| rest)
    });
    drop(admin);
    assert_eq!(reading.join().unwrap().unwrap(), b"");
    assert!(to_admin.write_all(b"hi").is_err());
}
