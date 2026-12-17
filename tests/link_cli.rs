// =============================================================================
// EH3D-LAB-BRIDGE - tests/link_cli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The link between a test record and the technical passport through the command line.

use eh3d_lab_bridge::cli::run;
use std::fs;
use std::path::Path;

fn call(list: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = list.iter().map(|s| s.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn put(dir: &Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    fs::write(&path, text).unwrap();
    path.to_str().unwrap().to_string()
}

fn record(note: &str) -> String {
    format!(
        r#"{{"instrument":"scope X1, serial 42","conditions":["25 C"],"quantity":"output voltage","data_file":"run1.csv","data_sha256":"{}","note":"{note}"}}"#,
        "a".repeat(64)
    )
}

fn passport(entry: &str) -> String {
    format!(
        r#"{{"project":"board","tools":[],"inputs":[],"outputs":[],"checks":[{entry}],"limitations":[],"pending":[]}}"#
    )
}

fn passport_with_records(entry: &str) -> String {
    format!(
        r#"{{"project":"board","tools":[],"inputs":[],"outputs":[],"checks":[],"records":[{entry}],"limitations":[],"pending":[]}}"#
    )
}

#[test]
fn the_entry_of_a_record_goes_into_the_records_of_a_passport_and_is_then_found() {
    let work = tempfile::tempdir().unwrap();
    let rec = put(work.path(), "r.json", &record(""));
    let (code, entry, _) = call(&["link", &rec]);
    assert_eq!(code, 0, "{entry}");
    assert!(entry.contains("\"name\": \"run1.csv\""), "{entry}");
    assert!(entry.contains("record_sha256"), "{entry}");
    let pass = put(work.path(), "p.json", &passport_with_records(&entry));
    let (code, text, _) = call(&["link-check", &rec, &pass]);
    assert_eq!(code, 0, "{text}");
    assert!(text.starts_with("cited"), "{text}");
    // a record that changed after it was cited is told apart
    let again = put(work.path(), "r2.json", &record("measured again"));
    let (code, text, _) = call(&["link-check", &again, &pass]);
    assert_eq!(code, 1, "{text}");
    assert!(text.starts_with("changed"), "{text}");
}

#[test]
fn the_entry_of_the_list_of_checks_is_still_printed_and_found() {
    let work = tempfile::tempdir().unwrap();
    let rec = put(work.path(), "r.json", &record(""));
    let (code, entry, _) = call(&["link", &rec, "--as-check"]);
    assert_eq!(code, 0, "{entry}");
    assert!(entry.contains("lab-record:run1.csv"), "{entry}");
    let pass = put(work.path(), "p.json", &passport(&entry));
    let (code, text, _) = call(&["link-check", &rec, &pass]);
    assert_eq!(code, 0, "{text}");
    assert!(text.starts_with("cited"), "{text}");
}

#[test]
fn a_passport_without_the_entry_and_a_changed_record_exit_1() {
    let work = tempfile::tempdir().unwrap();
    let rec = put(work.path(), "r.json", &record(""));
    let (_, entry, _) = call(&["link", &rec, "--as-check"]);
    let empty = put(work.path(), "e.json", &passport(""));
    let (code, text, _) = call(&["link-check", &rec, &empty]);
    assert_eq!(code, 1, "{text}");
    assert!(text.starts_with("not cited"), "{text}");
    let pass = put(work.path(), "p.json", &passport(&entry));
    let again = put(work.path(), "r2.json", &record("measured again"));
    let (code, text, _) = call(&["link-check", &again, &pass]);
    assert_eq!(code, 1, "{text}");
    assert!(text.starts_with("changed"), "{text}");
}

#[test]
fn an_incomplete_record_or_a_bad_file_ends_with_exit_2() {
    let work = tempfile::tempdir().unwrap();
    let rec = put(work.path(), "r.json", &record(""));
    let incomplete = put(
        work.path(),
        "i.json",
        r#"{"instrument":"","conditions":[],"quantity":"","data_file":"","data_sha256":""}"#,
    );
    assert_eq!(call(&["link", &incomplete]).0, 2);
    assert_eq!(call(&["link", &incomplete, "--as-check"]).0, 2);
    assert_eq!(call(&["link", &rec, "--other"]).0, 2);
    let broken = put(work.path(), "b.json", "{");
    assert_eq!(call(&["link", &broken]).0, 2);
    assert_eq!(call(&["link", "no-such-file.json"]).0, 2);
    assert_eq!(call(&["link-check", &rec, &broken]).0, 2);
    assert_eq!(call(&["link-check", &rec, "no-such-file.json"]).0, 2);
    assert_eq!(call(&["link-check", &rec]).0, 2);
    let not_text = work.path().join("n.json");
    fs::write(&not_text, [0xff, 0xfe, 0x00]).unwrap();
    assert_eq!(call(&["link-check", &rec, not_text.to_str().unwrap()]).0, 2);
}

#[test]
fn the_size_limit_of_the_settings_holds_for_the_passport() {
    let work = tempfile::tempdir().unwrap();
    let rec = put(work.path(), "r.json", &record(""));
    let big = put(work.path(), "big.json", &passport(&" ".repeat(2000)));
    let cfg = put(work.path(), "c.cfg", "max_file_bytes = 1000\n");
    assert_eq!(call(&["--config", &cfg, "link-check", &rec, &big]).0, 2);
}
