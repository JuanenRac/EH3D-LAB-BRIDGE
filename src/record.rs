// =============================================================================
// EH3D-LAB-BRIDGE - src/record.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// SPDX-License-Identifier: GPL-3.0-or-later
//! The test record: which instrument, under which conditions, with which data. It is stored as JSON so a test can be repeated from it.

use crate::error::LbriError;
use crate::Code;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

/// The configuration and the data of one test.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestRecord {
    /// The instrument, with its model and serial number.
    pub instrument: String,
    /// The conditions of the test (temperature, supply, probe, range...), one per entry.
    #[serde(default)]
    pub conditions: Vec<String>,
    /// The settings of the instrument by name (range, bandwidth, coupling...), so that the test can be set up again. A record without any has the same JSON and
    /// hash as before the field existed.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "unique_settings"
    )]
    pub instrument_settings: BTreeMap<String, String>,
    /// What was measured, such as `output voltage`.
    pub quantity: String,
    /// The name of the data file, as written by the person.
    pub data_file: String,
    /// The SHA-256 of the data file, in lower-case hexadecimal.
    pub data_sha256: String,
    /// A free note.
    #[serde(default)]
    pub note: String,
    /// The manufacturing profiles the tested piece was made under, as `cite` of EH3D-MANUFACTURING-PROFILE writes a citation. A record without any has the same
    /// JSON and hash as before the field existed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<ProfileCitation>,
}

/// A citation of one content of a manufacturing profile. Nothing here reads the profile: `check-citation` of the profile program judges it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileCitation {
    /// The name of the profile.
    pub profile: String,
    /// `machine` or `supplier`.
    pub kind: String,
    /// The version the profile says it is, when it says one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<NonZeroU32>,
    /// The SHA-256 of the content of the profile.
    pub sha256: String,
}

impl ProfileCitation {
    fn is_complete(&self) -> bool {
        !self.profile.trim().is_empty()
            && matches!(self.kind.as_str(), "machine" | "supplier")
            && is_sha256(&self.sha256)
    }
}

/// Whether the text is 64 lower-case hexadecimal digits.
fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Something wrong in a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The code.
    pub code: Code,
    /// What it is about.
    pub subject: &'static str,
    /// What is wrong, in English.
    pub message: String,
}

/// A JSON object of settings that refuses a name written twice: without this the last value would silently take the place of the others.
fn unique_settings<'de, D>(deserializer: D) -> Result<BTreeMap<String, String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct Unique;
    impl<'de> serde::de::Visitor<'de> for Unique {
        type Value = BTreeMap<String, String>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("an object of text values")
        }

        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Self::Value, A::Error> {
            let mut out = BTreeMap::new();
            while let Some((name, value)) = map.next_entry::<String, String>()? {
                if out.insert(name.clone(), value).is_some() {
                    return Err(serde::de::Error::custom(format!(
                        "the setting `{name}` is written twice"
                    )));
                }
            }
            Ok(out)
        }
    }
    deserializer.deserialize_map(Unique)
}

/// The SHA-256 of some bytes as lower-case hexadecimal.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl TestRecord {
    /// Read a record from JSON (unknown fields are refused).
    pub fn from_json(text: &str) -> Result<TestRecord, LbriError> {
        // the byte order mark that some editors of Windows put at the start of a UTF-8 file is not part of the text
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        // a JSON array would be read as a list of the fields in order, so only an object is a record
        if !text.trim_start().starts_with('{') {
            return Err(LbriError::BadJson("a JSON object was expected".into()));
        }
        serde_json::from_str(text).map_err(|e| LbriError::BadJson(e.to_string()))
    }

    /// The record as pretty JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// What keeps this record from being accepted: no instrument, no conditions, no quantity, no data or a hash that is not 64 hexadecimal digits. When the
    /// bytes of the data file are given, a hash that does not match them is reported too.
    pub fn check(&self, data: Option<&[u8]>) -> Vec<Finding> {
        let mut out = Vec::new();
        let mut add = |code: Code, subject: &'static str, message: &str| {
            out.push(Finding {
                code,
                subject,
                message: message.to_string(),
            })
        };
        if self.instrument.trim().is_empty() {
            add(
                Code::IncompleteRecord,
                "instrument",
                "the record names no instrument",
            );
        }
        if self.conditions.is_empty() || self.conditions.iter().any(|c| c.trim().is_empty()) {
            add(
                Code::IncompleteRecord,
                "conditions",
                "the conditions are missing or one is empty",
            );
        }
        if self
            .instrument_settings
            .iter()
            .any(|(name, value)| name.trim().is_empty() || value.trim().is_empty())
        {
            add(
                Code::IncompleteRecord,
                "instrument_settings",
                "a setting of the instrument has no name or no value",
            );
        }
        if self.quantity.trim().is_empty() {
            add(
                Code::IncompleteRecord,
                "quantity",
                "the record does not say what was measured",
            );
        }
        if self.data_file.trim().is_empty() {
            add(
                Code::IncompleteRecord,
                "data_file",
                "the record names no data file",
            );
        }
        if self.profiles.iter().any(|p| !p.is_complete()) {
            add(
                Code::IncompleteRecord,
                "profiles",
                "a citation of a profile has no name, a kind that is not machine or supplier, or a hash that is not 64 lower-case hexadecimal digits",
            );
        }
        if !is_sha256(&self.data_sha256) {
            add(
                Code::IncompleteRecord,
                "data_sha256",
                "the hash is not 64 lower-case hexadecimal digits",
            );
        } else if let Some(bytes) = data {
            if sha256_hex(bytes) != self.data_sha256 {
                add(
                    Code::HashMismatch,
                    "data_sha256",
                    "the data file has other content than the record was made from",
                );
            }
        }
        out
    }

    /// What differs in how two tests were set up: the instrument, its settings, the conditions and the quantity. The data file, its hash and the note are not
    /// compared, because a repeated test has data of its own. An empty list says that the second test was set up as the first, as far as the records tell.
    pub fn setup_differences(&self, other: &TestRecord) -> Vec<String> {
        let mut out = Vec::new();
        if self.instrument.trim() != other.instrument.trim() {
            out.push(format!(
                "instrument: `{}` -> `{}`",
                self.instrument.trim(),
                other.instrument.trim()
            ));
        }
        if self.quantity.trim() != other.quantity.trim() {
            out.push(format!(
                "quantity: `{}` -> `{}`",
                self.quantity.trim(),
                other.quantity.trim()
            ));
        }
        // the order in which the conditions were written says nothing; how many times one is written is kept
        let count = |list: &[String]| {
            let mut map: BTreeMap<String, usize> = BTreeMap::new();
            for condition in list {
                *map.entry(condition.trim().to_string()).or_default() += 1;
            }
            map
        };
        let (before, after) = (count(&self.conditions), count(&other.conditions));
        let all: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
        for condition in all {
            let (a, b) = (
                before.get(condition).copied().unwrap_or(0),
                after.get(condition).copied().unwrap_or(0),
            );
            if a > b {
                out.push(format!("condition only in the first: `{condition}`"));
            } else if b > a {
                out.push(format!("condition only in the second: `{condition}`"));
            }
        }
        let names: BTreeSet<&String> = self
            .instrument_settings
            .keys()
            .chain(other.instrument_settings.keys())
            .collect();
        for name in names {
            match (
                self.instrument_settings.get(name),
                other.instrument_settings.get(name),
            ) {
                (Some(a), Some(b)) if a.trim() == b.trim() => {}
                (Some(a), Some(b)) => out.push(format!(
                    "setting `{name}`: `{}` -> `{}`",
                    a.trim(),
                    b.trim()
                )),
                (Some(_), None) => out.push(format!("setting only in the first: `{name}`")),
                _ => out.push(format!("setting only in the second: `{name}`")),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(data: &[u8]) -> TestRecord {
        TestRecord {
            instrument: "Scope X, serial 123".into(),
            conditions: vec!["supply 5.0 V".into(), "probe x10".into()],
            instrument_settings: BTreeMap::new(),
            quantity: "output voltage".into(),
            data_file: "run1.csv".into(),
            data_sha256: sha256_hex(data),
            note: String::new(),
            profiles: Vec::new(),
        }
    }

    #[test]
    fn a_record_keeps_the_citations_of_the_profiles_and_one_without_any_is_written_as_before() {
        let mut r = record(b"x");
        assert!(!r.to_json().contains("profiles"));
        r.profiles.push(ProfileCitation {
            profile: "House".into(),
            kind: "supplier".into(),
            version: NonZeroU32::new(2),
            sha256: "a".repeat(64),
        });
        assert!(r.check(Some(b"x")).is_empty());
        assert_eq!(TestRecord::from_json(&r.to_json()).unwrap(), r);
        for spoil in [0, 1, 2] {
            let mut bad = r.clone();
            match spoil {
                0 => bad.profiles[0].profile = " ".into(),
                1 => bad.profiles[0].kind = "shop".into(),
                _ => bad.profiles[0].sha256 = "A".repeat(64),
            }
            let subjects: Vec<&str> = bad.check(None).iter().map(|f| f.subject).collect();
            assert_eq!(subjects, vec!["profiles"], "{spoil}");
        }
    }

    #[test]
    fn the_hash_is_the_known_sha256() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn a_complete_record_passes_and_repeats_from_its_json() {
        let r = record(b"x");
        assert!(r.check(Some(b"x")).is_empty());
        assert_eq!(TestRecord::from_json(&r.to_json()).unwrap(), r);
    }

    #[test]
    fn a_record_without_an_instrument_is_rejected() {
        let mut r = record(b"x");
        r.instrument = "  ".into();
        let f = r.check(None);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].code.as_str(), "PHOENIX-LBRI-002");
        assert_eq!(f[0].subject, "instrument");
    }

    #[test]
    fn every_missing_part_is_reported() {
        let mut r = record(b"x");
        r.conditions.clear();
        r.quantity.clear();
        r.data_file.clear();
        r.data_sha256 = "ABC".into();
        let subjects: Vec<&str> = r.check(None).iter().map(|f| f.subject).collect();
        assert_eq!(
            subjects,
            vec!["conditions", "quantity", "data_file", "data_sha256"]
        );
    }

    #[test]
    fn changed_data_gives_a_hash_mismatch() {
        let r = record(b"x");
        let f = r.check(Some(b"y"));
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].code.as_str(), "PHOENIX-LBRI-003");
    }

    #[test]
    fn unknown_fields_are_refused() {
        let r = record(b"x");
        let bad = r.to_json().replace("\"note\"", "\"notes\"");
        assert!(matches!(
            TestRecord::from_json(&bad),
            Err(LbriError::BadJson(_))
        ));
    }

    #[test]
    fn the_hash_of_nothing_and_of_a_large_block_are_the_known_sha256() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        let block = vec![b'a'; 1_000_000];
        assert_eq!(
            sha256_hex(&block),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn a_text_that_is_not_a_record_is_an_error_and_never_a_panic() {
        for text in ["", " ", "null", "[]", "12", "{", "{}", "\u{feff}{}"] {
            assert!(
                matches!(TestRecord::from_json(text), Err(LbriError::BadJson(_))),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_field_the_record_does_not_know_is_refused() {
        let text = record(b"x").to_json().replace("\"note\"", "\"comment\"");
        assert!(matches!(
            TestRecord::from_json(&text),
            Err(LbriError::BadJson(_))
        ));
    }

    #[test]
    fn a_hash_in_upper_case_or_of_the_wrong_length_is_incomplete_and_one_condition_in_blanks_too() {
        let mut upper = record(b"x");
        upper.data_sha256 = upper.data_sha256.to_uppercase();
        let mut short = record(b"x");
        short.data_sha256.pop();
        let mut blank = record(b"x");
        blank.conditions.push("   ".into());
        for (r, subject) in [
            (upper, "data_sha256"),
            (short, "data_sha256"),
            (blank, "conditions"),
        ] {
            let found = r.check(Some(b"x"));
            assert_eq!(found.len(), 1, "{subject}");
            assert_eq!(found[0].subject, subject);
            assert_eq!(found[0].code, Code::IncompleteRecord);
        }
    }

    #[test]
    fn data_with_other_content_is_a_mismatch_and_without_the_data_nothing_is_compared() {
        let r = record(b"first");
        let changed = r.check(Some(b"second"));
        assert_eq!(changed.len(), 1);
        assert_eq!(changed[0].code, Code::HashMismatch);
        assert!(r.check(None).is_empty());
        assert!(r.check(Some(b"first")).is_empty());
    }

    #[test]
    fn an_empty_record_names_every_missing_part_in_a_fixed_order() {
        let r = TestRecord {
            instrument: String::new(),
            conditions: vec![],
            instrument_settings: BTreeMap::new(),
            quantity: String::new(),
            data_file: String::new(),
            data_sha256: String::new(),
            note: String::new(),
            profiles: Vec::new(),
        };
        let subjects: Vec<&str> = r.check(None).iter().map(|f| f.subject).collect();
        assert_eq!(
            subjects,
            [
                "instrument",
                "conditions",
                "quantity",
                "data_file",
                "data_sha256"
            ]
        );
    }

    #[test]
    fn a_json_array_is_not_a_record() {
        let hash = sha256_hex(b"x");
        let text = format!(r#"["scope",["bench"],"voltage","run.csv","{hash}",""]"#);
        assert!(matches!(
            TestRecord::from_json(&text),
            Err(LbriError::BadJson(_))
        ));
    }

    #[test]
    fn a_record_cut_at_any_place_is_an_error_and_never_a_panic() {
        let mut r = record(b"x");
        r.note = "25 \u{b0}C \u{6e2c}".into();
        let text = r.to_json();
        for end in (0..text.len()).filter(|i| text.is_char_boundary(*i)) {
            assert!(
                matches!(
                    TestRecord::from_json(&text[..end]),
                    Err(LbriError::BadJson(_))
                ),
                "cut at {end}"
            );
        }
    }

    #[test]
    fn a_field_written_twice_is_refused() {
        let text = record(b"x")
            .to_json()
            .replacen('{', "{\"quantity\":\"current\",", 1);
        assert!(matches!(
            TestRecord::from_json(&text),
            Err(LbriError::BadJson(_))
        ));
    }

    #[test]
    fn the_settings_of_the_instrument_are_kept_and_an_old_record_keeps_its_json() {
        let plain = record(b"x");
        assert!(!plain.to_json().contains("instrument_settings"));
        let mut set = plain.clone();
        set.instrument_settings
            .insert("range".into(), "10 V".into());
        set.instrument_settings
            .insert("coupling".into(), "DC".into());
        assert!(set.check(None).is_empty());
        assert_eq!(TestRecord::from_json(&set.to_json()).unwrap(), set);
        set.instrument_settings.insert("probe".into(), "  ".into());
        let found = set.check(None);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].subject, "instrument_settings");
        let twice = plain.to_json().replacen(
            '{',
            "{\"instrument_settings\":{\"range\":\"1 V\",\"range\":\"10 V\"},",
            1,
        );
        assert!(matches!(
            TestRecord::from_json(&twice),
            Err(LbriError::BadJson(_))
        ));
    }

    #[test]
    fn a_repeated_test_is_compared_by_its_setup_and_not_by_its_data() {
        let mut first = record(b"x");
        first
            .instrument_settings
            .insert("range".into(), "10 V".into());
        let mut again = first.clone();
        again.conditions.reverse();
        again.data_file = "run2.csv".into();
        again.data_sha256 = sha256_hex(b"other data");
        again.note = "the second run".into();
        assert!(first.setup_differences(&again).is_empty());
        again.instrument = "Scope Y".into();
        again.quantity = "output current".into();
        again.conditions = vec!["supply 5.0 V".into(), "probe x1".into()];
        again
            .instrument_settings
            .insert("range".into(), "1 V".into());
        again
            .instrument_settings
            .insert("bandwidth".into(), "20 MHz".into());
        let differences = first.setup_differences(&again);
        assert_eq!(differences.len(), 6, "{differences:?}");
        assert!(differences[0].starts_with("instrument:"));
        assert!(differences.contains(&"condition only in the first: `probe x10`".to_string()));
        assert!(differences.contains(&"condition only in the second: `probe x1`".to_string()));
        assert!(differences.contains(&"setting `range`: `10 V` -> `1 V`".to_string()));
        assert!(differences.contains(&"setting only in the second: `bandwidth`".to_string()));
        assert_eq!(again.setup_differences(&first).len(), 6);
    }

    #[test]
    fn a_record_saved_with_a_byte_order_mark_is_read() {
        let r = record(b"x");
        let text = format!("\u{feff}{}", r.to_json());
        assert_eq!(TestRecord::from_json(&text).unwrap(), r);
        assert!(TestRecord::from_json(&format!("\u{feff}{text}")).is_err());
        assert!(TestRecord::from_json("\u{feff}").is_err());
    }

    #[test]
    fn a_field_written_twice_a_hash_in_capitals_and_a_hash_of_the_wrong_length_are_refused() {
        let r = record(b"x");
        let twice = r.to_json().replacen(
            "\"quantity\"",
            "\"instrument\": \"another\",\n  \"quantity\"",
            1,
        );
        assert!(matches!(
            TestRecord::from_json(&twice),
            Err(LbriError::BadJson(_))
        ));
        for bad in [
            r.data_sha256.to_uppercase(),
            r.data_sha256[..63].to_string(),
            format!("{}0", r.data_sha256),
            format!("{}g", &r.data_sha256[..63]),
            String::new(),
        ] {
            let mut changed = r.clone();
            changed.data_sha256 = bad.clone();
            let found = changed.check(Some(b"x"));
            assert_eq!(found.len(), 1, "{bad:?}");
            assert_eq!(found[0].subject, "data_sha256");
            assert_eq!(found[0].code, Code::IncompleteRecord, "{bad:?}");
        }
    }

    #[test]
    fn a_condition_that_is_only_blanks_and_a_name_of_only_blanks_are_empty() {
        let mut r = record(b"x");
        r.conditions = vec!["supply 5 V".into(), " \t ".into()];
        r.data_file = "\n".into();
        let subjects: Vec<&str> = r.check(None).iter().map(|f| f.subject).collect();
        assert_eq!(subjects, vec!["conditions", "data_file"]);
    }
}
