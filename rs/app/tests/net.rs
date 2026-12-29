use optieleven_app::key::{Key, Whose};
use optieleven_app::net::{NetError, get, virustotal};
use optieleven_app::picture::{painted_jpeg, thumbnail};

fn jpeg(width: u32, height: u32, color: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    painted_jpeg(width, height, color).unwrap()
}

#[test]
fn does_not_connect_to_anything_else() {
    for wrong in [
        "https://example.com/",
        "http://store.steampowered.com/api/x",
        "https://store.steampowered.com/login",
        // it needs the key, so it only goes through its own door
        "https://www.virustotal.com/api/v3/files/00",
        "",
    ] {
        assert_eq!(get(wrong, 1000), Err(NetError::NotAllowed), "{wrong}");
    }
}

#[test]
fn makes_a_small_picture() {
    let big = jpeg(600, 900, |_, _| [200, 30, 30]);
    let small = thumbnail(&big, 200, 300).unwrap();
    assert!(small.image.starts_with(&[0xff, 0xd8, 0xff]) && small.image.len() < big.len());
    let (r, g, b) = small.color;
    assert!(r > 180 && g < 60 && b < 60, "{:?}", small.color);
    // its own small one comes out again: that is how it is kept
    assert!(thumbnail(&small.image, 200, 300).is_some());
}

#[test]
fn a_picture_of_another_shape_is_cut_not_squashed() {
    // red in the middle and blue on the sides, which fall outside
    let wide =
        jpeg(900, 300, |x, _| if (350..550).contains(&x) { [220, 20, 20] } else { [20, 20, 220] });
    let (r, _, b) = thumbnail(&wide, 200, 300).unwrap().color;
    assert!(r > 150 && b < 90, "{r} {b}");
}

#[test]
fn the_color_is_the_one_that_is_seen_not_the_gray() {
    let mostly_gray = jpeg(300, 450, |x, _| if x < 60 { [20, 160, 90] } else { [40, 40, 42] });
    let (r, g, b) = thumbnail(&mostly_gray, 200, 300).unwrap().color;
    assert!(g > r + 40 && g > b + 30, "{r} {g} {b}");
}

#[test]
fn what_is_not_a_picture_of_a_store_is_nothing() {
    let half = jpeg(600, 900, |_, _| [1, 2, 3])[..200].to_vec();
    let mut huge = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    huge.extend([0, 0, 0x4e, 0x20, 0, 0, 0x4e, 0x20, 8, 2, 0, 0, 0]);
    let other = b"BM\x46\0\0\0".to_vec();
    for wrong in
        [&b"<html>not found</html>"[..], b"", &[0xff, 0xd8, 0xff], &half[..20], &huge, &other]
    {
        assert!(thumbnail(wrong, 200, 300).is_none());
    }
}

/// The real store. It needs the network, so it runs on GitHub: `cargo test -- --ignored the_real_store`.
#[test]
#[ignore = "it goes to the network"]
fn the_real_store_answers() {
    use optieleven_core::games::steam::{
        cover_url, details_url, read_details, read_search, search_url,
    };
    let text = |url: &str| String::from_utf8(get(url, 2 << 20).unwrap()).unwrap();
    let found = read_search(&text(&search_url("cyberpunk 2077").unwrap())).unwrap();
    assert_eq!(found[0].id, 1_091_500);
    let details = read_details(&text(&details_url(1_091_500)), 1_091_500).unwrap();
    assert!(details.asks().min.gpu.is_some(), "{details:?}");
    let cover = get(&cover_url(1_091_500), 4 << 20).unwrap();
    assert!(thumbnail(&cover, 200, 300).is_some());
    assert_eq!(get(&cover_url(1), 4 << 20), Err(NetError::Missing));
}

#[test]
fn only_a_fingerprint_goes_to_virustotal() {
    let key = Key::new(Whose::VirusTotal, &"0".repeat(64)).unwrap();
    for wrong in ["", "../users/me", "C:\\a.exe", &"g".repeat(64), &"0".repeat(65)] {
        assert_eq!(virustotal(wrong, &key), Err(NetError::NotAllowed), "{wrong}");
    }
}

/// The real VirusTotal, with a key that is not one.
#[test]
#[ignore = "it goes to the network"]
fn the_real_virustotal_refuses_a_made_up_key() {
    use optieleven_core::files::virustotal::{Trouble, reply};
    let key = Key::new(Whose::VirusTotal, &"0".repeat(64)).unwrap();
    let (status, body) = virustotal(&"a".repeat(64), &key).unwrap();
    assert_eq!(reply(status, &body, 0), Err(Trouble::Key), "{status}: {body}");
}
