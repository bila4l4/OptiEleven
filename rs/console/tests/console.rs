//! What is written in the terminal, and what comes out.

use std::path::PathBuf;

use optieleven_console::{Order, Preset, chosen, of_profile, table};
use optieleven_core::catalog::built_in;
use optieleven_core::words::Words;

fn order(words: &[&str]) -> Option<Order> {
    Order::of(words.iter().map(|word| word.to_string()))
}

#[test]
fn it_understands_its_words_and_the_ones_of_2_9() {
    assert_eq!(order(&["--status"]), Some(Order::Status));
    assert_eq!(order(&["-Status"]), Some(Order::Status));
    let recommended = Some(Order::Preset(Preset::Recommended));
    assert_eq!(order(&["--preset", "recommended"]), recommended);
    assert_eq!(order(&["-Preset", "Recomendado", "-NoGui"]), recommended);
    // the old name of the same one
    for name in ["advanced", "Avanzado", "Competitivo"] {
        assert_eq!(order(&["--preset", name]), Some(Order::Preset(Preset::Advanced)));
    }
    let profile = Some(Order::Profile(PathBuf::from(r"C:\My profile.json")));
    assert_eq!(order(&["--profile", r"C:\My profile.json"]), profile);
    assert_eq!(order(&["-NoGui", "-Config", r"C:\My profile.json"]), profile);
}

#[test]
fn what_it_does_not_understand_changes_nothing() {
    let bad: [&[&str]; 9] = [
        &[],
        &["--preset"],
        &["--preset", "everything"],
        &["--profile"],
        &["--status", "--preset", "recommended"],
        &["--preset", "recommended", "--preset", "advanced"],
        &["--preset", "recommended", "more"],
        &["status"],
        &["--help"],
    ];
    for words in bad {
        assert_eq!(order(words), None, "{words:?}");
    }
}

#[test]
fn a_preset_only_turns_on_what_can_be_undone_and_is_off() {
    let tweaks = built_in().tweaks;
    let all = chosen(&tweaks, Preset::Recommended, &|_| Some(false));
    assert!(!all.is_empty());
    for id in &all {
        let t = tweaks.iter().find(|t| t.id == *id).unwrap();
        assert!(t.reversible && !t.retired && t.presets.contains(&"recommended".into()), "{id}");
    }
    assert!(chosen(&tweaks, Preset::Advanced, &|_| Some(false)).len() > all.len());
    assert_eq!(chosen(&tweaks, Preset::Recommended, &|_| Some(true)), Vec::<String>::new());
    // what does not apply to this PC is not tried
    assert_eq!(chosen(&tweaks, Preset::Recommended, &|_| None), Vec::<String>::new());
}

#[test]
fn a_profile_says_what_it_leaves_out() {
    let tweaks = built_in().tweaks;
    let for_ever = tweaks.iter().find(|t| !t.reversible && !t.retired).unwrap();
    let on = tweaks.iter().find(|t| t.reversible && !t.retired).unwrap();
    let ids = [on.id.clone(), for_ever.id.clone(), "of another version".into()];
    let (take, out) = of_profile(&tweaks, &ids, &|_| Some(false));
    assert_eq!(take, std::slice::from_ref(&on.id));
    assert_eq!(out, [for_ever.id.clone(), "of another version".into()]);
    // one that is on already is not left out: there is nothing to do with it
    assert_eq!(
        of_profile(&tweaks, std::slice::from_ref(&on.id), &|_| Some(true)),
        (vec![], vec![])
    );
}

#[test]
fn the_table_has_a_line_for_each_tweak_in_columns() {
    let tweaks = built_in().tweaks;
    let text = table(&tweaks, &Words::new("en"), &|t| Some(t.id == tweaks[0].id));
    let lines: Vec<&str> = text.lines().collect();
    let shown = tweaks.iter().filter(|t| !t.retired).count();
    assert_eq!(lines.len(), shown + 2);
    assert!(lines[0].starts_with("Category"), "{}", lines[0]);
    let column = lines[0].find("Applied").unwrap();
    for line in &lines[2..] {
        let last: String = line.chars().skip(column).collect();
        assert!(["yes", "no"].contains(&last.trim()), "{line}");
    }
}
