// =============================================================================
// EH3D-LAB-BRIDGE - tests/instrument_corpus.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! A pass over a synthetic corpus of Touchstone files and delimited tables, with a fixed seed: every file is read back with the values it was written from, and a
//! damaged file is read or refused, never a panic. The files are made by the test; no instrument has written any of them.

use eh3d_lab_bridge::config::Config;
use eh3d_lab_bridge::curve::Curve;
use eh3d_lab_bridge::table::{Column, Layout};
use eh3d_lab_bridge::touchstone::{Network, Part};

/// A small generator with a fixed seed, so a failure can be repeated.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> usize {
        (self.next() % n) as usize
    }

    fn value(&mut self) -> f64 {
        (self.below(200_001) as f64 - 100_000.0) / 1000.0
    }
}

/// A Touchstone file and the real parts of its first trace.
fn network_file(seed: &mut Seeded, ports: usize, points: usize) -> (String, Vec<f64>, Vec<f64>) {
    let unit = ["Hz", "kHz", "MHz", "GHz"][seed.below(4)];
    let mut text = format!("! synthetic\n# {unit} S RI R 50\n");
    let (mut frequencies, mut first) = (Vec::new(), Vec::new());
    for point in 0..points {
        let f = (point * 10 + 1 + seed.below(10)) as f64;
        frequencies.push(f);
        text.push_str(&format!("{f}"));
        for pair in 0..ports * ports {
            let (re, im) = (seed.value(), seed.value());
            if pair == 0 {
                first.push(re);
            }
            // with more than two ports a row of the matrix starts a new line
            if ports > 2 && pair > 0 && pair % ports == 0 {
                text.push('\n');
            }
            text.push_str(&format!(" {re:?} {im:?}"));
        }
        text.push_str(if seed.below(3) == 0 {
            " ! note\n"
        } else {
            "\n"
        });
    }
    (text, frequencies, first)
}

/// A table with a preamble and the curve it holds.
fn table_file(seed: &mut Seeded, points: usize) -> (Layout, String, Vec<f64>, Vec<f64>) {
    let (delimiter, mark) = [(',', ","), (';', ";"), ('\t', "\t")][seed.below(3)];
    let decimal_comma = delimiter != ',' && seed.below(2) == 0;
    let skip = seed.below(4);
    let mut text = "preamble of the export\n".repeat(skip);
    text.push_str(&format!("index{mark}TIME{mark}\"CH 1\"\n"));
    let (mut x, mut y) = (Vec::new(), Vec::new());
    for point in 0..points {
        let (at, v) = (point as f64 / 8.0, seed.value());
        x.push(at);
        y.push(v);
        let written = |n: f64| {
            let n = format!("{n:?}");
            if decimal_comma {
                n.replace('.', ",")
            } else {
                n
            }
        };
        text.push_str(&format!(
            "{point}{mark}{}{mark}{}\n",
            written(at),
            written(v)
        ));
    }
    let layout = Layout {
        delimiter,
        skip,
        x: Column::Name("TIME".into()),
        x_unit: "s".into(),
        y: Column::Name("CH 1".into()),
        y_unit: "V".into(),
        u: None,
        decimal_comma,
    };
    (layout, text, x, y)
}

/// Cut the text somewhere or change one of its characters.
fn damaged(seed: &mut Seeded, text: &str) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    let at = seed.below(chars.len() as u64);
    match seed.below(3) {
        0 => chars.truncate(at),
        1 => chars[at] = ['"', '#', '!', '-', '.', ',', ';', 'x', '9', '\n'][seed.below(10)],
        _ => {
            chars.remove(at);
        }
    }
    chars.into_iter().collect()
}

#[test]
fn every_file_of_the_synthetic_corpus_reads_back_and_no_damage_panics() {
    let config = Config::default();
    let mut seed = Seeded(0x1f2e_3d4c_5b6a_7988);
    for _ in 0..60 {
        let ports = 1 + seed.below(4);
        let points = 1 + seed.below(12);
        let (text, frequencies, first) = network_file(&mut seed, ports, points);
        let network = Network::parse(&text, ports, &config).unwrap();
        let curve = network.curve("S11", Part::Re).unwrap();
        assert_eq!((&curve.x, &curve.y), (&frequencies, &first), "{text}");
        assert_eq!(Curve::from_csv(&curve.to_csv(), &config).unwrap(), curve);
        for _ in 0..20 {
            let broken = damaged(&mut seed, &text);
            if let Ok(network) = Network::parse(&broken, ports, &config) {
                let _ = network.curve("S11", Part::Db);
            }
        }

        let points = 1 + seed.below(30);
        let (layout, text, x, y) = table_file(&mut seed, points);
        let curve = layout.curve(&text, &config).unwrap();
        assert_eq!((&curve.x, &curve.y), (&x, &y), "{text}");
        for _ in 0..20 {
            let broken = damaged(&mut seed, &text);
            let _ = layout.curve(&broken, &config);
        }
    }
}

#[test]
fn a_trace_of_a_touchstone_file_is_compared_as_any_curve_from_the_command_line() {
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| {
        let path = dir.path().join(name);
        std::fs::write(&path, text).unwrap();
        path.to_string_lossy().into_owned()
    };
    let call = |list: &[&str]| {
        let args: Vec<String> = list.iter().map(|s| s.to_string()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = eh3d_lab_bridge::cli::run(&args, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    };
    let network = write(
        "filter.s2p",
        "# MHz S DB R 50\n1 -20 0 -1 10 -1 10 -20 0\n2 -18 0 -3 20 -3 20 -18 0\n",
    );
    let (code, out, err) = call(&["from-touchstone", &network, "S21", "db"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "x[MHz],y[dB]\n1.0,-1.0\n2.0,-3.0\n");
    let table = write("scope.csv", "Model;none\nTIME;CH1\n0;1,5\n1;2\n");
    let options = [
        "--x",
        "TIME",
        "--x-unit",
        "s",
        "--y",
        "2",
        "--y-unit",
        "V",
        "--delimiter",
        "semicolon",
        "--skip",
        "1",
        "--decimal-comma",
    ];
    let mut args = vec!["from-table", table.as_str()];
    args.extend(options);
    let (code, out, err) = call(&args);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "x[s],y[V]\n0.0,1.5\n1.0,2.0\n");
    assert_eq!(call(&["from-touchstone", &table, "S11", "db"]).0, 2);
    assert_eq!(call(&["from-touchstone", &network, "S31", "db"]).0, 2);
    assert_eq!(call(&["from-touchstone", &network, "S21", "power"]).0, 2);
    assert_eq!(call(&["from-table", &table, "--x", "1"]).0, 2);
    args.push("--skip");
    assert_eq!(call(&args).0, 2);
}
