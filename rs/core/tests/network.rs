//! The network: what is read of it and how the test of lag is told. Only reading, and only inside this PC.

use std::net::{IpAddr, UdpSocket};

use optieleven_core::network::dns::{Dns, answer_time, question};
use optieleven_core::network::lag::{Stretch, Verdict, stretch, verdict};
use optieleven_core::network::{adapters, middle, ping};

#[test]
fn counts_what_is_lost_and_the_bad_moments() {
    let mut times = vec![Some(20.0); 95];
    times.extend([Some(80.0), Some(90.0), Some(95.0), None, None]);
    let one = stretch(&times);
    assert_eq!((one.sent, one.answers, one.lost), (100, 98, 2.0));
    assert_eq!((one.usual, one.high), (Some(20.0), Some(20.0)));
    assert!(one.is_bad());
    let mut times = vec![Some(20.0); 90];
    times.extend([Some(60.0); 10]);
    assert_eq!(stretch(&times).high, Some(60.0));
    assert!(stretch(&times).is_bad());
    let mut times = vec![Some(20.0); 99];
    times.push(None);
    assert!(!stretch(&times).is_bad(), "one of a hundred is chance");
}

#[test]
fn says_where_the_trouble_is() {
    let good = stretch(&[Some(5.0); 50]);
    let bad = stretch(&[Some(5.0), None].repeat(25));
    let none = stretch(&[None; 20]);
    let nobody = Stretch::default();
    assert_eq!(verdict(&good, &good, true), Verdict::Fine);
    // a router can answer late and pass everything well
    assert_eq!(verdict(&bad, &good, true), Verdict::Fine);
    assert_eq!(verdict(&good, &bad, true), Verdict::Outside);
    assert_eq!(verdict(&bad, &bad, true), Verdict::Wifi);
    assert_eq!(verdict(&bad, &bad, false), Verdict::Cable);
    assert_eq!(verdict(&none, &bad, false), Verdict::Unknown);
    assert_eq!(verdict(&good, &none, false), Verdict::NoInternet);
    assert_eq!(verdict(&nobody, &none, false), Verdict::Nobody);
}

#[test]
fn knows_the_servers_that_it_offers() {
    for dns in Dns::ALL {
        assert_eq!(Dns::of(&dns.id()), Some(dns));
        assert_eq!(Dns::known(&dns.servers()), Some(dns));
    }
    let one: IpAddr = "8.8.4.4".parse().unwrap();
    assert_eq!(Dns::known(&[one]), Some(Dns::Google));
    let own: IpAddr = "192.168.1.5".parse().unwrap();
    assert_eq!(Dns::known(&[own]), None);
    assert_eq!(Dns::known(&[one, own]), None);
}

#[test]
fn asks_a_server_for_a_name_and_waits_for_its_answer() {
    let ask = question(0x1234, "www.example.com");
    assert_eq!(&ask[..6], [0x12, 0x34, 1, 0, 0, 1]);
    assert_eq!(&ask[12..], b"\x03www\x07example\x03com\x00\x00\x01\x00\x01");

    let server = UdpSocket::bind("127.0.0.1:0").unwrap();
    let place = server.local_addr().unwrap();
    std::thread::spawn(move || {
        let mut text = [0; 512];
        let (length, from) = server.recv_from(&mut text).unwrap();
        // of another question first: it does not count
        server.send_to(&[0; 12], from).unwrap();
        text[2] |= 0x80;
        server.send_to(&text[..length], from).unwrap();
    });
    assert!(answer_time(place, "www.example.com").is_some());
    let deaf = UdpSocket::bind("127.0.0.1:0").unwrap();
    assert_eq!(answer_time(deaf.local_addr().unwrap(), "www.example.com"), None);
}

#[test]
fn the_middle_one() {
    assert_eq!(middle(&mut [3.0, 1.0, 2.0]), Some(2.0));
    assert_eq!(middle(&mut []), None);
}

#[test]
fn this_pc_answers_itself() {
    let time = ping("127.0.0.1".parse().unwrap()).expect("it is this PC");
    assert!(time < 1000.0);
}

#[test]
fn reads_the_adapters_of_this_pc() {
    for one in adapters() {
        println!(
            "{} {:?} {} bit/s",
            if one.wifi { "Wi-Fi" } else { "cable" },
            one.gateway.is_some(),
            one.speed
        );
        assert!(one.guid.starts_with('{') && !one.name.is_empty() && one.gateway.is_some());
    }
}
