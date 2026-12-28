use optieleven_core::fake::FakeSystem;
use optieleven_core::system::{
    Kind, RegState, ServiceState, System, TaskState, decode, encode, same_value, why,
};
use serde_json::{Value, json};

const KEY: &str = r"HKLM:\SOFTWARE\A";

#[test]
fn dword_minus_one() {
    for value in [json!("-1"), json!(-1), json!(4294967295_u32)] {
        assert_eq!(encode(&value, Kind::DWord).unwrap(), [0xff; 4], "{value}");
    }
    assert_eq!(decode(&[0xff; 4], Kind::DWord), json!(-1));
}

#[test]
fn a_number_that_does_not_fit_is_an_error() {
    assert!(encode(&json!(4294967296_i64), Kind::DWord).is_err());
    assert!(encode(&json!("abc"), Kind::DWord).is_err());
    assert!(encode(&json!([1, 300]), Kind::Binary).is_err());
    assert!(encode(&Value::Null, Kind::String).is_err());
}

#[test]
fn every_kind_comes_back() {
    let mut sys = FakeSystem::default();
    let cases = [
        (Kind::DWord, json!(7)),
        (Kind::QWord, json!(5000000000_i64)),
        (Kind::String, json!("Telemetría")),
        (Kind::String, json!("")),
        (Kind::ExpandString, json!("%SystemRoot%\\x")),
        (Kind::MultiString, json!(["a", "ñ"])),
        (Kind::MultiString, json!([])),
        (Kind::Binary, json!([0, 255])),
    ];
    for (kind, value) in cases {
        sys.set_reg(KEY, "N", &value, kind).unwrap();
        let state = sys.reg(KEY, "N").unwrap();
        assert_eq!((state.exists, state.kind, state.value), (true, Some(kind), value));
    }
}

#[test]
fn text_with_an_odd_end() {
    // some programs save text without the final zero, or with half a letter: it is still read
    assert_eq!(decode(&[b'a', 0], Kind::String), json!("a"));
    assert_eq!(decode(&[b'a', 0, 9], Kind::String), json!("a"));
    assert_eq!(decode(&[b'a', 0, 0, 0, b'b', 0], Kind::String), json!("a"));
}

#[test]
fn same_value_like_powershell() {
    let state = |value: Value, kind| RegState {
        path: KEY.into(),
        name: "N".into(),
        exists: true,
        value,
        kind: Some(kind),
    };
    assert!(same_value(&state(json!(1), Kind::DWord), &json!("1")));
    assert!(same_value(&state(json!("Deny"), Kind::String), &json!("deny")));
    assert!(!same_value(&state(json!(0), Kind::DWord), &json!(1)));
    let missing = FakeSystem::default().reg(KEY, "N").unwrap();
    assert!(!same_value(&missing, &json!("")));
}

#[test]
fn state_json() {
    let missing = FakeSystem::default().reg(KEY, "N").unwrap();
    assert_eq!(
        serde_json::to_string(&missing).unwrap(),
        r#"{"Path":"HKLM:\\SOFTWARE\\A","Name":"N","Exists":false,"Value":null,"Kind":null}"#
    );
    let service = ServiceState { name: "X".into(), start: 2, delayed: true };
    assert_eq!(
        serde_json::to_string(&service).unwrap(),
        r#"{"Name":"X","Start":2,"Delayed":true}"#
    );
    let task = TaskState { task: r"\M\T".into(), enabled: true };
    assert_eq!(serde_json::to_string(&task).unwrap(), r#"{"Task":"\\M\\T","Enabled":true}"#);
}

#[test]
fn names_ignore_upper_case() {
    let mut sys = FakeSystem::default();
    sys.set_reg(KEY, "Name", &json!(1), Kind::DWord).unwrap();
    assert!(sys.reg(r"hklm:\software\a", "NAME").unwrap().exists);
    sys.delete_reg(r"hklm:\software\a", "NAME").unwrap();
    assert!(!sys.reg(KEY, "Name").unwrap().exists);
    sys.delete_reg(KEY, "Name").unwrap();
}

#[test]
fn an_error_that_windows_has_no_words_for_says_its_number() {
    let of =
        |code: u32| why(&windows::core::Error::from_hresult(windows::core::HRESULT(code as i32)));
    assert_eq!(of(0x8004_1002), "error 0x80041002");
    assert!(!of(0x8007_0005).is_empty() && !of(0x8007_0005).contains("0x"));
}
