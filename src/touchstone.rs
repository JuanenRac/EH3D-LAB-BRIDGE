// =============================================================================
// EH3D-LAB-BRIDGE - src/touchstone.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// SPDX-License-Identifier: GPL-3.0-or-later
//! Touchstone files of network parameters, version 1.x, read from the public specification of the IBIS Open Forum.
//!
//! ```text
//! ! a comment
//! # MHz S MA R 50
//! 100  0.9 -10   2.0 170   0.05 80   0.8 -20
//! ```
//!
//! The number of ports comes from the extension (`.s1p`, `.s2p`, ... `.s32p`), as the specification says. The option line gives the unit of the frequency, the
//! parameter (S, Y, Z, G or H), the way each pair is written (MA, DB or RI) and the reference resistance. With two ports the pairs of one frequency are written in
//! the order 11, 21, 12, 22; with any other number of ports, row by row. The noise data that may follow the parameters of a two-port file is counted and not used.
//! A file of version 2.0 (with keywords in brackets) is refused. No file written by a real instrument has been read.

use crate::config::Config;
use crate::curve::Curve;
use crate::error::LbriError;

/// The most ports a file may say it has.
pub const MAX_PORTS: usize = 32;

/// The way a pair of numbers is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Magnitude and angle in degrees.
    Ma,
    /// Magnitude in decibels and angle in degrees.
    Db,
    /// Real and imaginary part.
    Ri,
}

/// The part of a parameter that becomes the y of a curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The magnitude in decibels.
    Db,
    /// The magnitude.
    Mag,
    /// The angle in degrees.
    Deg,
    /// The real part.
    Re,
    /// The imaginary part.
    Im,
}

impl Part {
    /// The part that a word of the command line names.
    pub fn from_word(word: &str) -> Option<Part> {
        match word {
            "db" => Some(Part::Db),
            "mag" => Some(Part::Mag),
            "deg" => Some(Part::Deg),
            "re" => Some(Part::Re),
            "im" => Some(Part::Im),
            _ => None,
        }
    }

    /// The unit of the curve. Version 1.x writes every parameter as a ratio to the reference resistance, so the linear parts have the unit 1.
    pub fn unit(self) -> &'static str {
        match self {
            Part::Db => "dB",
            Part::Deg => "deg",
            Part::Mag | Part::Re | Part::Im => "1",
        }
    }
}

/// What a Touchstone file holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Network {
    /// The unit of the frequencies, as the option line names it: `Hz`, `kHz`, `MHz` or `GHz`.
    pub frequency_unit: &'static str,
    /// The parameter: `S`, `Y`, `Z`, `G` or `H`.
    pub parameter: char,
    /// The way the pairs are written.
    pub format: Format,
    /// The reference resistance in ohms.
    pub resistance: f64,
    /// The number of ports.
    pub ports: usize,
    /// The frequencies, strictly increasing, in `frequency_unit`.
    pub frequency: Vec<f64>,
    /// For each frequency, the `ports * ports` pairs in the order of the file.
    pub data: Vec<Vec<(f64, f64)>>,
    /// The lines of noise data after the parameters of a two-port file; they are not used.
    pub noise_points: usize,
}

struct Options {
    frequency_unit: &'static str,
    parameter: char,
    format: Format,
    resistance: f64,
}

fn bad(line: usize, what: impl Into<String>) -> LbriError {
    LbriError::BadCurve {
        line,
        what: what.into(),
    }
}

/// The number of ports that the name of a file says: the extension `.sNp`.
pub fn ports_of(name: &str) -> Option<usize> {
    let (_, extension) = name.rsplit_once('.')?;
    let extension = extension.to_ascii_lowercase();
    let digits = extension.strip_prefix('s')?.strip_suffix('p')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|n| (1..=MAX_PORTS).contains(n))
}

fn number(word: &str, line: usize) -> Result<f64, LbriError> {
    let value: f64 = word
        .parse()
        .map_err(|_| bad(line, format!("`{word}` is not a number")))?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(bad(line, "a value is not finite"))
    }
}

/// The option line: every word is optional and has a default (GHz, S, MA, 50 ohms).
fn options(text: &str, line: usize) -> Result<Options, LbriError> {
    let mut out = Options {
        frequency_unit: "GHz",
        parameter: 'S',
        format: Format::Ma,
        resistance: 50.0,
    };
    let mut words = text.split_whitespace();
    while let Some(word) = words.next() {
        match word.to_ascii_lowercase().as_str() {
            "hz" => out.frequency_unit = "Hz",
            "khz" => out.frequency_unit = "kHz",
            "mhz" => out.frequency_unit = "MHz",
            "ghz" => out.frequency_unit = "GHz",
            "s" => out.parameter = 'S',
            "y" => out.parameter = 'Y',
            "z" => out.parameter = 'Z',
            "g" => out.parameter = 'G',
            "h" => out.parameter = 'H',
            "ma" => out.format = Format::Ma,
            "db" => out.format = Format::Db,
            "ri" => out.format = Format::Ri,
            "r" => {
                let value = words
                    .next()
                    .ok_or_else(|| bad(line, "`R` has no resistance after it"))?;
                out.resistance = number(value, line)?;
                if out.resistance <= 0.0 {
                    return Err(bad(line, "the reference resistance is not positive"));
                }
            }
            _ => return Err(bad(line, format!("the option `{word}` is not known"))),
        }
    }
    Ok(out)
}

impl Network {
    /// Read the text of a file that has `ports` ports.
    pub fn parse(text: &str, ports: usize, config: &Config) -> Result<Network, LbriError> {
        if !(1..=MAX_PORTS).contains(&ports) {
            return Err(bad(0, "the number of ports is not between 1 and 32"));
        }
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let wanted = 1 + 2 * ports * ports;
        let mut option: Option<Options> = None;
        let mut frequency: Vec<f64> = Vec::new();
        let mut data = Vec::new();
        let mut record: Vec<f64> = Vec::new();
        let mut noise_points = 0;
        for (index, raw) in text.lines().enumerate() {
            let line = index + 1;
            let content = raw.split('!').next().unwrap_or("").trim();
            if content.is_empty() {
                continue;
            }
            if content.starts_with('[') {
                return Err(bad(
                    line,
                    "a file of version 2.0 (keywords in brackets) is not read",
                ));
            }
            if let Some(rest) = content.strip_prefix('#') {
                // the specification says that only the first option line counts
                if option.is_none() {
                    option = Some(options(rest, line)?);
                }
                continue;
            }
            if option.is_none() {
                return Err(bad(line, "data comes before the option line (`#`)"));
            }
            let values = content
                .split_whitespace()
                .map(|word| number(word, line))
                .collect::<Result<Vec<f64>, _>>()?;
            // noise data starts, in a two-port file, with a line of five numbers whose frequency does not go on increasing
            let starts_noise = ports == 2
                && record.is_empty()
                && values.len() == 5
                && frequency.last().is_some_and(|&last| values[0] <= last);
            if noise_points > 0 || starts_noise {
                if values.len() != 5 {
                    return Err(bad(line, "a line of noise data has five numbers"));
                }
                noise_points += 1;
                continue;
            }
            record.extend(values);
            if record.len() > wanted {
                return Err(bad(
                    line,
                    format!("a frequency of this file has {wanted} numbers, and there are more"),
                ));
            }
            if record.len() < wanted {
                continue;
            }
            let f = record[0];
            if f < 0.0 {
                return Err(bad(line, "a frequency is negative"));
            }
            if frequency.last().is_some_and(|&last| f <= last) {
                return Err(bad(line, "the frequencies do not increase"));
            }
            if frequency.len() >= config.max_points {
                return Err(LbriError::TooLarge {
                    what: "points of the curve",
                });
            }
            frequency.push(f);
            data.push(record[1..].chunks(2).map(|p| (p[0], p[1])).collect());
            record.clear();
        }
        if !record.is_empty() {
            return Err(bad(0, "the file ends in the middle of a frequency"));
        }
        let Some(option) = option else {
            return Err(bad(0, "there is no option line (`#`)"));
        };
        if frequency.is_empty() {
            return Err(bad(0, "the file has no data"));
        }
        if matches!(option.parameter, 'G' | 'H') && ports != 2 {
            return Err(bad(0, "G and H parameters are of two ports only"));
        }
        Ok(Network {
            frequency_unit: option.frequency_unit,
            parameter: option.parameter,
            format: option.format,
            resistance: option.resistance,
            ports,
            frequency,
            data,
            noise_points,
        })
    }

    /// The place of a trace such as `S21` in the pairs of a frequency. With more than nine ports the two numbers are separated: `S10_2`.
    fn place(&self, trace: &str) -> Result<usize, LbriError> {
        let wrong = || {
            bad(
                0,
                format!(
                    "`{trace}` is not a trace of this file: {} parameters of {} ports, such as {0}11",
                    self.parameter, self.ports
                ),
            )
        };
        let mut chars = trace.chars();
        let letter = chars.next().ok_or_else(wrong)?;
        if !letter.eq_ignore_ascii_case(&self.parameter) {
            return Err(wrong());
        }
        let rest = chars.as_str();
        let (row, column) = match rest.split_once('_') {
            Some(pair) => pair,
            None if rest.len() == 2 && rest.is_ascii() => rest.split_at(1),
            None => return Err(wrong()),
        };
        let port = |s: &str| {
            s.parse::<usize>()
                .ok()
                .filter(|n| (1..=self.ports).contains(n))
                .ok_or_else(wrong)
        };
        let (row, column) = (port(row)?, port(column)?);
        Ok(if self.ports == 2 {
            (column - 1) * 2 + (row - 1)
        } else {
            (row - 1) * self.ports + (column - 1)
        })
    }

    /// One part of one trace against the frequency, as a curve of this program. The part that the file writes is taken as it is; another one is computed.
    pub fn curve(&self, trace: &str, part: Part) -> Result<Curve, LbriError> {
        let place = self.place(trace)?;
        let mut y = Vec::with_capacity(self.data.len());
        for pairs in &self.data {
            let (a, b) = pairs[place];
            if self.format == Format::Ma && a < 0.0 {
                return Err(bad(0, "a magnitude is negative"));
            }
            let value = value_of(self.format, a, b, part);
            if !value.is_finite() {
                return Err(bad(
                    0,
                    "the part asked for has no finite value at some frequency (a magnitude of zero has no decibels)",
                ));
            }
            y.push(value);
        }
        Ok(Curve {
            x_unit: self.frequency_unit.to_string(),
            y_unit: part.unit().to_string(),
            x: self.frequency.clone(),
            y,
            u: None,
        })
    }
}

fn value_of(format: Format, a: f64, b: f64, part: Part) -> f64 {
    let magnitude = match format {
        Format::Ma => a,
        Format::Db => 10f64.powf(a / 20.0),
        Format::Ri => a.hypot(b),
    };
    match (format, part) {
        (Format::Db, Part::Db) | (Format::Ma, Part::Mag) | (Format::Ri, Part::Re) => a,
        (Format::Ma | Format::Db, Part::Deg) | (Format::Ri, Part::Im) => b,
        (_, Part::Db) => 20.0 * magnitude.log10(),
        (_, Part::Mag) => magnitude,
        (Format::Ri, Part::Deg) => b.atan2(a).to_degrees(),
        (_, Part::Re) => magnitude * b.to_radians().cos(),
        (_, Part::Im) => magnitude * b.to_radians().sin(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str, ports: usize) -> Result<Network, LbriError> {
        Network::parse(text, ports, &Config::default())
    }

    fn line_of(text: &str, ports: usize) -> usize {
        match read(text, ports) {
            Err(LbriError::BadCurve { line, .. }) => line,
            other => panic!("{text:?} gave {other:?}"),
        }
    }

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} {b}");
    }

    #[test]
    fn a_two_port_file_is_read_in_the_order_of_the_specification() {
        let text = "! made by a test\n# MHz S MA R 50\n100 0.1 1 0.2 2 0.3 3 0.4 4 ! first\n200 0.5 5 0.6 6 0.7 7 0.8 8\n";
        let n = read(text, 2).unwrap();
        assert_eq!((n.frequency_unit, n.parameter, n.ports), ("MHz", 'S', 2));
        for (trace, first) in [("S11", 0.1), ("S21", 0.2), ("s12", 0.3), ("S22", 0.4)] {
            let c = n.curve(trace, Part::Mag).unwrap();
            assert_eq!(c.x, vec![100.0, 200.0]);
            assert_eq!(c.y[0], first, "{trace}");
            assert_eq!((c.x_unit.as_str(), c.y_unit.as_str()), ("MHz", "1"));
        }
        assert_eq!(n.curve("S21", Part::Deg).unwrap().y, vec![2.0, 6.0]);
    }

    #[test]
    fn more_than_two_ports_are_read_row_by_row_over_several_lines() {
        let text = "# Hz S RI R 50\n1 11 0 12 0 13 0\n 21 0 22 0 23 0\n 31 0 32 0 33 0\n";
        let n = read(text, 3).unwrap();
        assert_eq!(n.curve("S12", Part::Re).unwrap().y, vec![12.0]);
        assert_eq!(n.curve("S31", Part::Re).unwrap().y, vec![31.0]);
        assert_eq!(n.curve("S3_2", Part::Re).unwrap().y, vec![32.0]);
    }

    #[test]
    fn the_defaults_of_the_option_line_are_those_of_the_specification() {
        let n = read("#\n1 0.5 90\n", 1).unwrap();
        assert_eq!(
            (n.frequency_unit, n.parameter, n.format, n.resistance),
            ("GHz", 'S', Format::Ma, 50.0)
        );
        near(n.curve("S11", Part::Re).unwrap().y[0], 0.0);
        near(n.curve("S11", Part::Im).unwrap().y[0], 0.5);
        near(
            n.curve("S11", Part::Db).unwrap().y[0],
            20.0 * 0.5f64.log10(),
        );
    }

    #[test]
    fn each_way_of_writing_a_pair_gives_the_same_parts() {
        for text in [
            "# kHz S MA R 75\n1 10 45\n",
            "# kHz S DB R 75\n1 20 45\n",
            "# kHz S RI R 75\n1 7.0710678118654755 7.0710678118654755\n",
        ] {
            let n = read(text, 1).unwrap();
            for (part, want) in [
                (Part::Mag, 10.0),
                (Part::Db, 20.0),
                (Part::Deg, 45.0),
                (Part::Re, 7.071_067_811_865_475_5),
                (Part::Im, 7.071_067_811_865_475_5),
            ] {
                near(n.curve("S11", part).unwrap().y[0], want);
            }
        }
    }

    #[test]
    fn noise_data_after_a_two_port_file_is_counted_and_not_used() {
        let text = "# GHz S MA R 50\n2 1 0 1 0 1 0 1 0\n22 1 0 1 0 1 0 1 0\n4 0.7 0.64 69 0.38\n18 2.7 0.46 -30 0.4\n";
        let n = read(text, 2).unwrap();
        assert_eq!(n.frequency, vec![2.0, 22.0]);
        assert_eq!(n.noise_points, 2);
    }

    #[test]
    fn what_is_not_a_file_of_version_one_is_refused_with_its_line() {
        assert_eq!(line_of("", 1), 0);
        assert_eq!(line_of("! only a comment\n", 1), 0);
        assert_eq!(line_of("# Hz\n", 1), 0);
        assert_eq!(line_of("1 0 0\n", 1), 1);
        assert_eq!(line_of("[Version] 2.0\n# Hz S RI R 50\n1 0 0\n", 1), 1);
        assert_eq!(line_of("# Hz X\n1 0 0\n", 1), 1);
        assert_eq!(line_of("# Hz R\n1 0 0\n", 1), 1);
        assert_eq!(line_of("# Hz R -1\n1 0 0\n", 1), 1);
        assert_eq!(line_of("# Hz\n1 0 abc\n", 1), 2);
        assert_eq!(line_of("# Hz\n1 0 nan\n", 1), 2);
        assert_eq!(line_of("# Hz\n1 0 0 0\n", 1), 2);
        assert_eq!(line_of("# Hz\n2 0 0\n1 0 0\n", 1), 3);
        assert_eq!(line_of("# Hz\n-1 0 0\n", 1), 2);
        assert_eq!(line_of("# Hz\n1 0\n", 1), 0);
        assert_eq!(line_of("# Hz H\n1 0 0\n", 1), 0);
        assert!(matches!(
            Network::parse(
                "# Hz\n1 0 0\n2 0 0\n",
                1,
                &Config {
                    max_points: 1,
                    ..Config::default()
                }
            ),
            Err(LbriError::TooLarge { .. })
        ));
    }

    #[test]
    fn a_trace_that_the_file_does_not_have_and_a_value_without_decibels_are_refused() {
        let n = read("# Hz S MA R 50\n1 0 0\n", 1).unwrap();
        for trace in ["", "S", "S1", "S21", "Y11", "S01", "S1_9", "S1é"] {
            assert!(n.curve(trace, Part::Mag).is_err(), "{trace}");
        }
        assert!(n.curve("S11", Part::Db).is_err());
        let negative = read("# Hz S MA R 50\n1 -1 0\n", 1).unwrap();
        assert!(negative.curve("S11", Part::Mag).is_err());
    }

    #[test]
    fn the_number_of_ports_comes_from_the_extension() {
        assert_eq!(ports_of("a.s1p"), Some(1));
        assert_eq!(ports_of("dir.x/filter.S2P"), Some(2));
        assert_eq!(ports_of("big.s32p"), Some(32));
        for name in ["a.s0p", "a.s33p", "a.snp", "a.sp", "a.csv", "s2p", "a.s+2p"] {
            assert_eq!(ports_of(name), None, "{name}");
        }
    }
}
