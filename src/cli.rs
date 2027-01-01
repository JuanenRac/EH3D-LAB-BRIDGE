// =============================================================================
// EH3D-LAB-BRIDGE - src/cli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// SPDX-License-Identifier: GPL-3.0-or-later
//! The command line. It is a thin layer: parsing the arguments and printing; the work lives in the other modules.
//!
//! Exit codes: 0 done and nothing found, 1 findings or a comparison that is outside the tolerance, 2 the input or the arguments are unusable,
//! 3 a comparison that could not be judged (no tolerance, an unknown uncertainty or an uncertainty too large to say; `exit_on_unjudged = no` turns this off).

use crate::compare::{compare, Verdict};
use crate::config::Config;
use crate::curve::Curve;
use crate::error::LbriError;
use crate::record::{sha256_hex, TestRecord};
use crate::table::{Column, Layout};
use crate::touchstone::{self, Network, Part};
use eh3d_cli_kit::out::CheckedOut;
use eh3d_cli_kit::text::one_line;
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;

const USAGE: &str = "\
eh3d-lab-bridge [--config FILE] <command>

  import <curve.csv>                       read a measured curve (header x[unit],y[unit] and optionally u[unit]) and print its summary and SHA-256
  from-touchstone <file.sNp> <trace> <db|mag|deg|re|im>
                                           print one trace of a Touchstone 1.x file (S21 for instance) as a curve in the CSV of this program
  from-table <file> --x COL --x-unit UNIT --y COL --y-unit UNIT [--u COL] [--delimiter comma|semicolon|tab] [--skip N] [--decimal-comma]
                                           print two columns of a delimited text file as a curve in the CSV of this program; a column is a number
                                           from 1 or its name in the line of names, and the layout is the one that is said here, never guessed
  compare <measured.csv> <simulated.csv>   deviation of the measured curve from the simulated one, with its uncertainty, as JSON
  record <record.json> [data.csv]          check a test record (instrument, conditions, quantity, hash); with the data file, check the hash too
  same-setup <first.json> <second.json>    say whether two complete records set up the test in the same way: instrument, settings, conditions, quantity
                                           (exit 1 and the differences when they do not); data and notes are not compared
  link <record.json> [data] [--as-check]   print the entry that cites the record in the section `records` of a technical passport (the hash of the record);
                                           with --as-check, the entry of the list of checks that passports made before that section used
  link-check <record.json> <passport.json> [data] say whether the passport cites the record, or cites it with other content (exit 1 when it does not)

The tolerance and the uncertainties come only from the settings file; without a tolerance the comparison is not judged.
Exit codes: 0 done, 1 findings or outside the tolerance, 2 unusable input, 3 compared but not judged (see exit_on_unjudged).
";

fn read_bytes(path: &Path, limit: u64) -> Result<Vec<u8>, LbriError> {
    let io = |source| LbriError::Io {
        path: path.to_path_buf(),
        source,
    };
    // the limit holds while reading: a pipe says it has no bytes and a file may grow after it was looked at
    let mut out = Vec::new();
    fs::File::open(path)
        .map_err(io)?
        .take(limit.saturating_add(1))
        .read_to_end(&mut out)
        .map_err(io)?;
    if out.len() as u64 > limit {
        return Err(LbriError::TooLarge { what: "input file" });
    }
    Ok(out)
}

/// Run the command line with the given arguments (without the program name). Returns the exit code.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    // a result cut short by a full disk or a closed pipe is not a result
    let mut checked = CheckedOut::new(out);
    let help = args.iter().any(|a| a == "--help" || a == "-h");
    let result = if help {
        let _ = checked.write_all(USAGE.as_bytes());
        Ok(0)
    } else {
        dispatch(args, &mut checked, err)
    };
    let code = match result {
        Ok(code) => code,
        Err(None) => {
            let _ = err.write_all(USAGE.as_bytes());
            2
        }
        Err(Some(error)) => {
            let _ = writeln!(err, "error: {}", one_line(&error.to_string()));
            2
        }
    };
    match checked.finish() {
        Ok(()) => code,
        Err(error) => {
            let _ = writeln!(
                err,
                "error: the result could not be written: {}",
                one_line(&error.to_string())
            );
            2
        }
    }
}

fn dispatch(
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<i32, Option<LbriError>> {
    let mut args = args.to_vec();
    let mut config = Config::default();
    if args.first().map(String::as_str) == Some("--config") {
        if args.len() < 3 {
            return Err(None);
        }
        let text = read_bytes(Path::new(&args[1]), 1024 * 1024).map_err(Some)?;
        // replacing the bytes that are not text would read a setting that is not the one that was written
        let text = String::from_utf8(text).map_err(|_| Some(LbriError::ConfigNotText))?;
        config = Config::parse(&text).map_err(Some)?;
        args.drain(..2);
    }
    let bytes = |path: &str| read_bytes(Path::new(path), config.max_file_bytes).map_err(Some);
    let parse = |raw: Vec<u8>| -> Result<Curve, Option<LbriError>> {
        let text = String::from_utf8(raw).map_err(|_| {
            Some(LbriError::BadCurve {
                line: 0,
                what: "the file is not UTF-8 text".into(),
            })
        })?;
        Curve::from_csv(&text, &config).map_err(Some)
    };
    let curve = |path: &str| -> Result<Curve, Option<LbriError>> { parse(bytes(path)?) };
    let rest: Vec<&str> = args.iter().map(String::as_str).collect();
    match rest.as_slice() {
        ["import", path] => {
            // read once: the hash that is printed is the one of the curve that is summed up
            let raw = bytes(path)?;
            let c = parse(raw.clone())?;
            let _ = writeln!(out, "points: {}", c.x.len());
            let _ = writeln!(
                out,
                "x: {} from {:?} to {:?}",
                one_line(&c.x_unit),
                c.x[0],
                c.x[c.x.len() - 1]
            );
            let _ = writeln!(out, "y: {}", one_line(&c.y_unit));
            let _ = writeln!(
                out,
                "uncertainty column: {}",
                if c.u.is_some() { "yes" } else { "no" }
            );
            let _ = writeln!(out, "sha256: {}", sha256_hex(&raw));
            Ok(0)
        }
        ["from-touchstone", path, trace, part] => {
            let Some(part) = Part::from_word(part) else {
                return Err(None);
            };
            let ports = touchstone::ports_of(path).ok_or_else(|| {
                Some(LbriError::BadCurve {
                    line: 0,
                    what: "the name of a Touchstone file ends in .s1p to .s32p".into(),
                })
            })?;
            let text = text_of(bytes(path)?)?;
            let network = Network::parse(&text, ports, &config).map_err(Some)?;
            let c = network.curve(trace, part).map_err(Some)?;
            let _ = write!(out, "{}", c.to_csv());
            Ok(0)
        }
        ["from-table", path, options @ ..] => {
            let layout = layout_of(options).ok_or(None)?;
            let text = text_of(bytes(path)?)?;
            let c = layout.curve(&text, &config).map_err(Some)?;
            let _ = write!(out, "{}", c.to_csv());
            Ok(0)
        }
        ["compare", measured, simulated] => {
            let result = compare(&curve(measured)?, &curve(simulated)?, &config).map_err(Some)?;
            let _ = writeln!(
                out,
                "{}",
                serde_json::to_string_pretty(&result).unwrap_or_default()
            );
            Ok(match result.verdict {
                Verdict::Outside => 1,
                Verdict::Within => 0,
                Verdict::Inconclusive | Verdict::NotJudged => {
                    if config.exit_on_unjudged {
                        3
                    } else {
                        0
                    }
                }
            })
        }
        ["record", path] | ["record", path, _] => {
            // replacing the bytes that are not text would accept a record that is not the one that was written
            let text = String::from_utf8(bytes(path)?)
                .map_err(|_| Some(LbriError::BadJson("the file is not UTF-8 text".into())))?;
            let record = TestRecord::from_json(&text).map_err(Some)?;
            let data = match rest.get(2) {
                Some(p) => Some(bytes(p)?),
                None => None,
            };
            let findings = record.check(data.as_deref());
            for f in &findings {
                let _ = writeln!(out, "{} [{}]: {}", f.code.as_str(), f.subject, f.message);
            }
            if data.is_none() {
                let _ = writeln!(
                    out,
                    "# no data file given: the hash was not compared with any data"
                );
            }
            let _ = writeln!(out, "# {} findings", findings.len());
            Ok(if findings.is_empty() { 0 } else { 1 })
        }
        ["same-setup", first, second] => {
            let records = [load_record(&bytes(first)?)?, load_record(&bytes(second)?)?];
            let mut incomplete = 0;
            for (record, which) in records.iter().zip(["first", "second"]) {
                for f in record.check(None) {
                    incomplete += 1;
                    let _ = writeln!(
                        out,
                        "{} [{which}: {}]: {}",
                        f.code.as_str(),
                        f.subject,
                        f.message
                    );
                }
            }
            if incomplete > 0 {
                let _ = writeln!(out, "# a record is not complete: nothing was compared");
                return Ok(1);
            }
            let differences = records[0].setup_differences(&records[1]);
            for difference in &differences {
                let _ = writeln!(out, "{}", one_line(difference));
            }
            let _ = writeln!(out, "# {} differences in the setup", differences.len());
            Ok(if differences.is_empty() { 0 } else { 1 })
        }
        ["link", path, tail @ ..]
            if matches!(tail, [] | ["--as-check"] | [_] | [_, "--as-check"]) =>
        {
            let record = load_record(&bytes(path)?)?;
            let as_check = tail.last() == Some(&"--as-check");
            let data = tail.first().filter(|word| **word != "--as-check");
            let data = data.map(|p| bytes(p)).transpose()?;
            if !data_agrees(&record, data.as_deref(), err) {
                return Ok(1);
            }
            let text = if as_check {
                let entry = crate::link::entry(&record).map_err(Some)?;
                serde_json::to_string_pretty(&entry)
            } else {
                let entry = crate::link::record_entry(&record).map_err(Some)?;
                serde_json::to_string_pretty(&entry)
            }
            .map_err(|e| Some(LbriError::BadJson(e.to_string())))?;
            let _ = writeln!(out, "{text}");
            Ok(0)
        }
        ["link-check", record_path, passport_path, tail @ ..] if tail.len() <= 1 => {
            let record = load_record(&bytes(record_path)?)?;
            let data = tail.first().map(|p| bytes(p)).transpose()?;
            if !data_agrees(&record, data.as_deref(), err) {
                return Ok(1);
            }
            let passport = String::from_utf8(bytes(passport_path)?).map_err(|_| {
                Some(LbriError::BadJson(
                    "the passport: the file is not UTF-8 text".into(),
                ))
            })?;
            match crate::link::link_status(&passport, &record).map_err(Some)? {
                crate::link::Link::Cited => {
                    let _ = writeln!(out, "cited: the passport cites this record");
                    Ok(0)
                }
                crate::link::Link::Changed => {
                    let _ = writeln!(
                        out,
                        "changed: the passport cites a record of this data file with other content (the record changed after it was cited)"
                    );
                    Ok(1)
                }
                crate::link::Link::NotCited => {
                    let _ = writeln!(out, "not cited: the passport does not cite this record");
                    Ok(1)
                }
            }
        }
        _ => Err(None),
    }
}

/// Whether the record may be cited with this data file. Without one it warns, as `record` does: nothing was compared.
fn data_agrees(record: &TestRecord, data: Option<&[u8]>, err: &mut dyn Write) -> bool {
    let Some(data) = data else {
        let _ = writeln!(
            err,
            "# no data file given: the hash was not compared with any data"
        );
        return true;
    };
    let findings = record.check(Some(data));
    for f in &findings {
        let _ = writeln!(err, "{} [{}]: {}", f.code.as_str(), f.subject, f.message);
    }
    findings.is_empty()
}

/// The text of a measurement file; bytes that are not text are refused, not replaced.
fn text_of(raw: Vec<u8>) -> Result<String, Option<LbriError>> {
    String::from_utf8(raw).map_err(|_| {
        Some(LbriError::BadCurve {
            line: 0,
            what: "the file is not UTF-8 text".into(),
        })
    })
}

/// The layout that the options of `from-table` say, or None when an option is unknown, repeated, without its value or a needed one is missing.
fn layout_of(options: &[&str]) -> Option<Layout> {
    let mut values: BTreeMap<&str, &str> = BTreeMap::new();
    let mut decimal_comma = false;
    let mut words = options.iter();
    while let Some(&word) = words.next() {
        match word {
            "--decimal-comma" if !decimal_comma => decimal_comma = true,
            "--x" | "--x-unit" | "--y" | "--y-unit" | "--u" | "--delimiter" | "--skip" => {
                let value = *words.next()?;
                if values.insert(word, value).is_some() {
                    return None;
                }
            }
            _ => return None,
        }
    }
    let delimiter = match values.get("--delimiter").copied() {
        None | Some("comma") => ',',
        Some("semicolon") => ';',
        Some("tab") => '\t',
        Some(_) => return None,
    };
    let skip = match values.get("--skip") {
        Some(n) => n.parse().ok()?,
        None => 0,
    };
    Some(Layout {
        delimiter,
        skip,
        x: Column::from_word(values.get("--x")?),
        x_unit: (*values.get("--x-unit")?).to_string(),
        y: Column::from_word(values.get("--y")?),
        y_unit: (*values.get("--y-unit")?).to_string(),
        u: values.get("--u").map(|w| Column::from_word(w)),
        decimal_comma,
    })
}

/// A record from the bytes of its file; bytes that are not text are refused, not replaced.
fn load_record(raw: &[u8]) -> Result<TestRecord, Option<LbriError>> {
    let text = std::str::from_utf8(raw)
        .map_err(|_| Some(LbriError::BadJson("the file is not UTF-8 text".into())))?;
    TestRecord::from_json(text).map_err(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A writer whose writes fail, as a full disk or a closed pipe.
    struct Broken;

    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("no room"))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_result_that_cannot_be_written_ends_with_the_exit_code_2() {
        let mut err = Vec::new();
        let code = run(&["--help".to_string()], &mut Broken, &mut err);
        assert_eq!(code, 2);
    }

    fn run_args(args: &[&str]) -> (i32, String, String) {
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&args, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn file(dir: &tempfile::TempDir, name: &str, text: &str) -> String {
        let p = dir.path().join(name);
        fs::write(&p, text).unwrap();
        p.to_string_lossy().into_owned()
    }

    #[test]
    fn a_record_is_not_cited_with_a_data_file_of_other_content_and_says_when_it_did_not_look() {
        let dir = tempfile::tempdir().unwrap();
        let data = file(&dir, "run1.csv", "x[s],y[V]\n0,1\n1,2\n");
        let other = file(&dir, "other.csv", "x[s],y[V]\n0,1\n1,3\n");
        let record = serde_json::json!({
            "instrument": "scope X1, serial 42",
            "conditions": ["25 C"],
            "quantity": "output voltage",
            "data_file": "run1.csv",
            "data_sha256": sha256_hex(&fs::read(&data).unwrap()),
        });
        let record = file(&dir, "record.json", &record.to_string());
        let (code, out, err) = run_args(&["link", &record]);
        assert_eq!(code, 0, "{err}");
        assert!(err.contains("no data file given"), "{err}");
        assert!(out.contains("record_sha256"), "{out}");
        let (code, _, err) = run_args(&["link", &record, &data, "--as-check"]);
        assert_eq!((code, err.as_str()), (0, ""));
        let (code, out, err) = run_args(&["link", &record, &other]);
        assert_eq!((code, out.as_str()), (1, ""), "{err}");
        let passport = file(&dir, "passport.json", "{}");
        assert_eq!(run_args(&["link-check", &record, &passport, &other]).0, 1);
    }

    #[test]
    fn import_prints_the_summary_and_the_hash() {
        // --help and -h are not a wrong use: the usage goes to the normal output
        for flag in ["--help", "-h"] {
            let (code, out, err) = run_args(&[flag]);
            assert_eq!(code, 0, "{flag}");
            assert!(!out.is_empty() && err.is_empty(), "{flag}");
        }
        let dir = tempfile::tempdir().unwrap();
        let f = file(&dir, "m.csv", "x[s],y[V]\n0,1\n1,2\n");
        let (code, out, _) = run_args(&["import", &f]);
        assert_eq!(code, 0);
        assert!(
            out.contains("points: 2") && out.contains("y: V") && out.contains("sha256: "),
            "{out}"
        );
    }

    #[test]
    fn compare_exits_1_only_when_outside_the_set_tolerance() {
        let dir = tempfile::tempdir().unwrap();
        let sim = file(&dir, "s.csv", "x[s],y[V]\n0,0\n10,10\n");
        let meas = file(&dir, "m.csv", "x[s],y[V]\n5,6\n");
        let (code, out, _) = run_args(&["compare", &meas, &sim]);
        assert_eq!(
            code, 3,
            "a comparison that was not judged must not look like a pass"
        );
        assert!(out.contains("\"verdict\": \"not_judged\""), "{out}");
        let off = file(&dir, "off.cfg", "exit_on_unjudged = no\n");
        let (code, _, _) = run_args(&["--config", &off, "compare", &meas, &sim]);
        assert_eq!(code, 0);
        let cfg = file(
            &dir,
            "c.cfg",
            "tolerance = 0.1\nmeasurement_uncertainty = 0.01\nsimulation_uncertainty = 0.01\n",
        );
        let (code, out, _) = run_args(&["--config", &cfg, "compare", &meas, &sim]);
        assert_eq!(code, 1);
        assert!(out.contains("\"verdict\": \"outside\""), "{out}");
    }

    #[test]
    fn unit_mismatch_and_bad_files_exit_2() {
        let dir = tempfile::tempdir().unwrap();
        let a = file(&dir, "a.csv", "x[s],y[V]\n1,1\n");
        let b = file(&dir, "b.csv", "x[s],y[A]\n1,1\n");
        let (code, _, err) = run_args(&["compare", &a, &b]);
        assert_eq!(code, 2);
        assert!(err.contains("PHOENIX-LBRI-004"), "{err}");
        let bad = file(&dir, "bad.csv", "nonsense\n");
        let (code, _, err) = run_args(&["import", &bad]);
        assert_eq!(code, 2);
        assert!(err.contains("PHOENIX-LBRI-001"), "{err}");
        assert_eq!(run_args(&["import", "missing.csv"]).0, 2);
        assert_eq!(run_args(&[]).0, 2);
    }

    #[test]
    fn record_is_checked_against_its_data() {
        let dir = tempfile::tempdir().unwrap();
        let data = file(&dir, "d.csv", "x[s],y[V]\n1,1\n");
        let hash = sha256_hex(b"x[s],y[V]\n1,1\n");
        let rec = file(
            &dir,
            "r.json",
            &format!(
                r#"{{"instrument":"Scope","conditions":["5 V"],"quantity":"v","data_file":"d.csv","data_sha256":"{hash}"}}"#
            ),
        );
        let (code, out, _) = run_args(&["record", &rec, &data]);
        assert_eq!(code, 0, "{out}");
        let other = file(&dir, "o.csv", "x[s],y[V]\n1,2\n");
        let (code, out, _) = run_args(&["record", &rec, &other]);
        assert_eq!(code, 1);
        assert!(out.contains("PHOENIX-LBRI-003"), "{out}");
        let none = file(
            &dir,
            "n.json",
            r#"{"instrument":"","conditions":[],"quantity":"v","data_file":"d.csv","data_sha256":"x"}"#,
        );
        let (code, out, _) = run_args(&["record", &none]);
        assert_eq!(code, 1);
        assert!(out.contains("[instrument]"), "{out}");
    }

    #[test]
    fn a_record_that_is_not_utf8_text_ends_with_2_and_is_not_accepted_with_replaced_letters() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("latin1.json");
        let mut bytes = br#"{"instrument":"scope","conditions":["25 "#.to_vec();
        bytes.push(0xB0);
        bytes.extend_from_slice(
            format!(
                r#"C"],"quantity":"v","data_file":"a.csv","data_sha256":"{}"}}"#,
                "0".repeat(64)
            )
            .as_bytes(),
        );
        fs::write(&path, bytes).unwrap();
        let (code, out, err) = run_args(&["record", path.to_str().unwrap()]);
        assert_eq!(code, 2, "{out}");
        assert!(err.contains("UTF-8"), "{err}");
        assert!(out.is_empty(), "{out}");
    }

    #[test]
    fn same_setup_exit_codes_and_a_setting_cannot_forge_a_line() {
        let dir = tempfile::tempdir().unwrap();
        let hash = "0".repeat(64);
        let text = |range: &str, instrument: &str| {
            format!(
                r#"{{"instrument":"{instrument}","conditions":["c"],"instrument_settings":{{"range":"{range}"}},"quantity":"q","data_file":"d.csv","data_sha256":"{hash}"}}"#
            )
        };
        let a = file(&dir, "a.json", &text("10 V", "scope"));
        let b = file(&dir, "b.json", &text("1 V\\nforged", "scope"));
        let none = file(&dir, "n.json", &text("10 V", ""));
        assert_eq!(run_args(&["same-setup", &a, &a]).0, 0);
        let (code, out, _) = run_args(&["same-setup", &a, &b]);
        assert_eq!(code, 1, "{out}");
        assert_eq!(out.lines().count(), 2, "{out}");
        let (code, out, _) = run_args(&["same-setup", &a, &none]);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("nothing was compared"), "{out}");
        assert_eq!(run_args(&["same-setup", &a]).0, 2);
        assert_eq!(run_args(&["same-setup", &a, "missing.json"]).0, 2);
    }

    #[test]
    fn a_record_checked_without_its_data_says_the_hash_was_not_compared() {
        let work = tempfile::tempdir().unwrap();
        let data = work.path().join("d.csv");
        let record = work.path().join("r.json");
        std::fs::write(&data, "abc").unwrap();
        std::fs::write(
            &record,
            r#"{"instrument":"i","conditions":["c"],"quantity":"q","data_file":"d.csv","data_sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"}"#,
        )
        .unwrap();
        let run = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = crate::cli::run(&args, &mut out, &mut err);
            (code, String::from_utf8(out).unwrap())
        };
        let (code, text) = run(&["record", record.to_str().unwrap()]);
        assert_eq!(code, 0);
        assert!(text.contains("the hash was not compared"), "{text}");
        let (code, text) = run(&["record", record.to_str().unwrap(), data.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        assert!(!text.contains("not compared"), "{text}");
    }

    #[test]
    fn names_read_from_the_input_cannot_start_a_line_of_their_own() {
        let work = tempfile::tempdir().unwrap();
        let file = |name: &str, text: &str| {
            let path = work.path().join(name);
            std::fs::write(&path, text).unwrap();
            path.to_string_lossy().into_owned()
        };
        let call = |list: &[&str]| {
            let args: Vec<String> = list.iter().map(|s| s.to_string()).collect();
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = run(&args, &mut out, &mut err);
            let out = String::from_utf8(out).unwrap();
            let err = String::from_utf8(err).unwrap();
            for c in out.chars().chain(err.chars()) {
                assert!(
                    c == '\n' || !(c.is_control() || c == '\u{2028}' || c == '\u{2029}'),
                    "{c:?} in {out}{err}"
                );
            }
            (code, out, err)
        };
        let curve = file("c.csv", "x[s\rforged],y[V\u{1b}forged\u{2028}]\n0,1\n1,2\n");
        let (code, out, err) = call(&["import", &curve]);
        assert_eq!(code, 0, "{out}{err}");
        assert!(out.contains("forged"), "{out}");
        for line in out.lines() {
            assert!(
                line.starts_with("points: ")
                    || line.starts_with("x: ")
                    || line.starts_with("y: ")
                    || line.starts_with("uncertainty column: ")
                    || line.starts_with("sha256: "),
                "{out}"
            );
        }
        let unknown = file("unknown.json", r#"{"x\nforged\u2028":1}"#);
        let (code, _, err) = call(&["record", &unknown]);
        assert_eq!(code, 2, "{err}");
        assert_eq!(err.lines().count(), 1, "{err}");
        assert!(err.contains("forged"), "{err}");
    }

    #[test]
    fn a_curve_a_record_and_a_settings_file_saved_with_a_byte_order_mark_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let data = "x[s],y[V]\n0,1\n1,2\n";
        let m = file(&dir, "m.csv", &format!("\u{feff}{data}"));
        let s = file(&dir, "s.csv", data);
        let cfg = file(
            &dir,
            "c.cfg",
            "\u{feff}tolerance = 5\nmeasurement_uncertainty = 0.1\nsimulation_uncertainty = 0.1\n",
        );
        let record = format!(
            "{{\"instrument\":\"i\",\"conditions\":[\"c\"],\"quantity\":\"q\",\"data_file\":\"d.csv\",\"data_sha256\":\"{}\"}}",
            sha256_hex(data.as_bytes())
        );
        let r = file(&dir, "r.json", &format!("\u{feff}{record}"));
        let d = file(&dir, "d.csv", data);
        assert_eq!(run_args(&["import", &m]).0, 0);
        assert_eq!(run_args(&["--config", &cfg, "compare", &m, &s]).0, 0);
        assert_eq!(run_args(&["record", &r, &d]).0, 0);
    }

    #[test]
    fn a_directory_and_a_file_that_is_not_text_exit_2_with_one_line() {
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join("binary.csv");
        fs::write(&binary, [0xff_u8, 0xfe, 0x00, 0x7b]).unwrap();
        let folder = dir.path().to_str().unwrap();
        let binary = binary.to_str().unwrap();
        for list in [
            vec!["import", folder],
            vec!["import", binary],
            vec!["compare", binary, binary],
            vec!["record", binary],
            vec!["record", folder],
            vec!["--config", folder, "import", binary],
        ] {
            let (code, out, err) = run_args(&list);
            assert_eq!(code, 2, "{list:?} {out}");
            assert!(err.starts_with("error: "), "{err}");
            assert_eq!(err.lines().count(), 1, "{err}");
        }
    }

    #[test]
    fn curves_in_other_units_exit_2_and_a_missing_second_file_is_a_usage_error() {
        let dir = tempfile::tempdir().unwrap();
        let volts = file(&dir, "v.csv", "x[s],y[V]\n0,1\n1,2\n");
        let amps = file(&dir, "a.csv", "x[s],y[A]\n0,1\n1,2\n");
        let (code, _, err) = run_args(&["compare", &volts, &amps]);
        assert_eq!(code, 2);
        assert_eq!(err.lines().count(), 1, "{err}");
        let (code, _, err) = run_args(&["compare", &volts]);
        assert_eq!(code, 2);
        assert!(err.contains("Exit codes"), "{err}");
    }

    #[test]
    fn a_settings_file_with_bytes_that_are_not_text_is_refused_and_not_read_with_replacements() {
        let dir = tempfile::tempdir().unwrap();
        let curve = file(&dir, "m.csv", "x[s],y[V]\n0,1\n1,2\n");
        let good = "tolerance = 5\nmeasurement_uncertainty = 0.1\nsimulation_uncertainty = 0.1\n";
        // the same text with a letter written in Latin-1 in a comment: one byte that is not UTF-8
        let mut latin1 = good.as_bytes().to_vec();
        latin1.extend_from_slice(b"# caf\xe9\n");
        let bad = dir.path().join("latin1.cfg");
        fs::write(&bad, &latin1).unwrap();
        let (code, out, err) = run_args(&["--config", bad.to_str().unwrap(), "import", &curve]);
        assert_eq!(code, 2, "{out}");
        assert!(out.is_empty(), "{out}");
        assert_eq!(err.lines().count(), 1, "{err}");
        assert!(
            err.starts_with("error: the settings file is not UTF-8 text"),
            "{err}"
        );
        // the same letter written in UTF-8 is read
        let ok = file(&dir, "utf8.cfg", &format!("{good}# café\n"));
        assert_eq!(run_args(&["--config", &ok, "import", &curve]).0, 0);
    }

    #[test]
    fn a_settings_file_that_is_not_text_is_refused_before_its_values_are_judged() {
        let dir = tempfile::tempdir().unwrap();
        let curve = file(&dir, "m.csv", "x[s],y[V]\n0,1\n1,2\n");
        // a stray byte inside a value, and a file in UTF-16 (a byte order mark of that encoding and zeros between the letters)
        let inside_a_value = b"tolerance = 5\xff\n".to_vec();
        let utf16: Vec<u8> = [0xff_u8, 0xfe]
            .into_iter()
            .chain("tolerance = 5\n".bytes().flat_map(|b| [b, 0]))
            .collect();
        for (name, bytes) in [("value.cfg", inside_a_value), ("utf16.cfg", utf16)] {
            let path = dir.path().join(name);
            fs::write(&path, &bytes).unwrap();
            let (code, _, err) = run_args(&["--config", path.to_str().unwrap(), "import", &curve]);
            assert_eq!(code, 2, "{name}");
            assert!(err.contains("not UTF-8 text"), "{name}: {err}");
            assert!(!err.contains("bad value"), "{name}: {err}");
        }
    }
}
