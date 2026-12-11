// =============================================================================
// EH3D-LAB-BRIDGE - src/link.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// SPDX-License-Identifier: GPL-3.0-or-later
//! The link between a test record and the technical passport of the project.
//!
//! A passport cites a record as one entry of its list of checks: the name is `lab-record:` and the name of the data file of the record, the verdict is `recorded`
//! (the record says what was measured and how; whether a measurement is good is judged by a comparison, not here) and the hash of the report is the SHA-256 of the
//! record. The passport is not read as a whole: only its list of checks is, so a field that a newer passport adds does not stop the link from being checked.
//! A record that changed after it was cited has another hash, and that is told apart from a record that was never cited.

use crate::error::LbriError;
use crate::record::TestRecord;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The start of the name of every check that cites a record.
pub const NAME_PREFIX: &str = "lab-record:";

/// The verdict that a check citing a record carries.
pub const VERDICT: &str = "recorded";

/// The entry that cites a record in the list of checks of a passport.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckEntry {
    /// `lab-record:` and the name of the data file.
    pub name: String,
    /// Always `recorded`.
    pub verdict: String,
    /// The SHA-256 of the record (64 lower-case hexadecimal digits).
    pub report_sha256: String,
}

/// Whether and how a passport cites a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// The passport cites this record, with this content.
    Cited,
    /// The passport cites a record of the same data file but with other content: the record changed after it was cited.
    Changed,
    /// The passport does not cite this record.
    NotCited,
}

/// The SHA-256 of a record: the compact JSON of its fields in the order of the format. The same record always has the same hash, and any change of any field
/// (the data hash, a condition, the note) changes it.
pub fn record_hash(record: &TestRecord) -> String {
    let text = serde_json::to_string(record).unwrap_or_default();
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The entry that cites the record. A record that is not complete (see [`TestRecord::check`]) cannot be cited, because the passport would then vouch for a test
/// that says nothing about how it was made.
pub fn entry(record: &TestRecord) -> Result<CheckEntry, LbriError> {
    if let Some(finding) = record.check(None).first() {
        return Err(LbriError::BadJson(format!(
            "the record is not complete, so it is not cited: {}",
            finding.message
        )));
    }
    Ok(CheckEntry {
        name: format!("{NAME_PREFIX}{}", record.data_file.trim()),
        verdict: VERDICT.to_string(),
        report_sha256: record_hash(record),
    })
}

/// Only the list of checks of a passport.
#[derive(Debug, Deserialize)]
struct PassportChecks {
    #[serde(default)]
    checks: Vec<CheckEntry>,
}

/// Whether the passport (as JSON text) cites the record.
pub fn link_status(passport_text: &str, record: &TestRecord) -> Result<Link, LbriError> {
    let text = passport_text
        .strip_prefix('\u{feff}')
        .unwrap_or(passport_text);
    if !text.trim_start().starts_with('{') {
        return Err(LbriError::BadJson(
            "the passport: a JSON object was expected".into(),
        ));
    }
    let passport: PassportChecks =
        serde_json::from_str(text).map_err(|e| LbriError::BadJson(format!("the passport: {e}")))?;
    let wanted = entry(record)?;
    let mut changed = false;
    for check in &passport.checks {
        if check.name != wanted.name {
            continue;
        }
        if check.report_sha256 == wanted.report_sha256 {
            return Ok(Link::Cited);
        }
        changed = true;
    }
    Ok(if changed {
        Link::Changed
    } else {
        Link::NotCited
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> TestRecord {
        TestRecord {
            instrument: "scope X1, serial 42".into(),
            conditions: vec!["25 C".into(), "5 V supply".into()],
            quantity: "output voltage".into(),
            data_file: "run1.csv".into(),
            data_sha256: "a".repeat(64),
            note: String::new(),
        }
    }

    fn passport_with(entries: &str) -> String {
        format!(
            r#"{{"project":"b","tools":[],"inputs":[],"outputs":[],"checks":[{entries}],"limitations":[],"pending":[],"future_field":1}}"#
        )
    }

    #[test]
    fn the_hash_of_a_record_is_fixed_by_its_content() {
        let r = record();
        assert_eq!(record_hash(&r), record_hash(&r.clone()));
        assert_eq!(record_hash(&r).len(), 64);
        let mut other = r.clone();
        other.note = "x".into();
        assert_ne!(record_hash(&r), record_hash(&other));
        let mut other = r.clone();
        other.conditions.reverse();
        assert_ne!(record_hash(&r), record_hash(&other));
        let mut other = r.clone();
        other.data_sha256 = "b".repeat(64);
        assert_ne!(record_hash(&r), record_hash(&other));
    }

    #[test]
    fn the_hash_of_a_known_record_is_pinned() {
        // if the order of the fields or the way the record is written changes, every hash that was ever cited would change with it
        let compact = format!(
            r#"{{"instrument":"scope X1, serial 42","conditions":["25 C","5 V supply"],"quantity":"output voltage","data_file":"run1.csv","data_sha256":"{}","note":""}}"#,
            "a".repeat(64)
        );
        assert_eq!(serde_json::to_string(&record()).unwrap(), compact);
        let expected: String = Sha256::digest(compact.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(record_hash(&record()), expected);
    }

    #[test]
    fn the_entry_names_the_data_file_and_carries_the_hash_of_the_record() {
        let e = entry(&record()).unwrap();
        assert_eq!(e.name, "lab-record:run1.csv");
        assert_eq!(e.verdict, "recorded");
        assert_eq!(e.report_sha256, record_hash(&record()));
    }

    #[test]
    fn an_incomplete_record_cannot_be_cited() {
        let mut r = record();
        r.conditions.clear();
        assert!(entry(&r).is_err());
        let mut r = record();
        r.data_sha256 = "short".into();
        assert!(entry(&r).is_err());
        let mut r = record();
        r.instrument = "  ".into();
        assert!(entry(&r).is_err());
    }

    #[test]
    fn a_passport_that_cites_the_record_is_found_and_unknown_fields_are_ignored() {
        let r = record();
        let e = entry(&r).unwrap();
        let json = serde_json::to_string(&e).unwrap();
        assert_eq!(link_status(&passport_with(&json), &r).unwrap(), Link::Cited);
        // with other checks around it
        let other = r#"{"name":"drc","verdict":"pass","report_sha256":"1111111111111111111111111111111111111111111111111111111111111111"}"#;
        let both = format!("{other},{json}");
        assert_eq!(link_status(&passport_with(&both), &r).unwrap(), Link::Cited);
    }

    #[test]
    fn a_record_that_changed_after_it_was_cited_is_told_apart_from_one_never_cited() {
        let r = record();
        let json = serde_json::to_string(&entry(&r).unwrap()).unwrap();
        let mut changed = r.clone();
        changed.note = "re-measured".into();
        assert_eq!(
            link_status(&passport_with(&json), &changed).unwrap(),
            Link::Changed
        );
        let mut another = r.clone();
        another.data_file = "run2.csv".into();
        assert_eq!(
            link_status(&passport_with(&json), &another).unwrap(),
            Link::NotCited
        );
        assert_eq!(link_status(&passport_with(""), &r).unwrap(), Link::NotCited);
    }

    #[test]
    fn a_passport_without_a_list_of_checks_cites_nothing() {
        assert_eq!(
            link_status(r#"{"project":"b"}"#, &record()).unwrap(),
            Link::NotCited
        );
    }

    #[test]
    fn a_passport_that_cannot_be_read_is_an_error_and_never_a_link() {
        let r = record();
        for text in [
            "",
            "{",
            "[]",
            "null",
            r#"{"checks":"x"}"#,
            r#"{"checks":[{"name":"a"}]}"#,
            r#"{"checks":[1]}"#,
        ] {
            assert!(link_status(text, &r).is_err(), "{text}");
        }
        // a byte order mark is not part of the text
        let json = serde_json::to_string(&entry(&r).unwrap()).unwrap();
        let with_mark = format!("\u{feff}{}", passport_with(&json));
        assert_eq!(link_status(&with_mark, &r).unwrap(), Link::Cited);
    }

    #[test]
    fn a_name_that_only_looks_like_the_entry_is_not_a_citation() {
        let r = record();
        let hash = record_hash(&r);
        for name in [
            "run1.csv",
            "LAB-RECORD:run1.csv",
            "lab-record: run1.csv",
            "lab-record:run1.csv ",
        ] {
            let text = passport_with(&format!(
                r#"{{"name":"{name}","verdict":"recorded","report_sha256":"{hash}"}}"#
            ));
            assert_eq!(link_status(&text, &r).unwrap(), Link::NotCited, "{name}");
        }
    }

    #[test]
    fn a_random_campaign_cites_every_record_once_and_never_another() {
        // fixed seed: a failure can be repeated
        let mut state = 0xFEED_FACE_CAFE_BEEFu64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for round in 0..200 {
            let mut a = record();
            a.data_file = format!("run{}.csv", next() % 5);
            a.note = format!("n{}", next() % 3);
            let mut b = record();
            b.data_file = format!("run{}.csv", next() % 5);
            b.note = format!("n{}", next() % 3);
            let json = serde_json::to_string(&entry(&a).unwrap()).unwrap();
            let text = passport_with(&json);
            assert_eq!(link_status(&text, &a).unwrap(), Link::Cited, "{round}");
            let status = link_status(&text, &b).unwrap();
            if a == b {
                assert_eq!(status, Link::Cited, "{round}");
            } else if a.data_file == b.data_file {
                assert_eq!(status, Link::Changed, "{round}");
            } else {
                assert_eq!(status, Link::NotCited, "{round}");
            }
        }
    }
}
