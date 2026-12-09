// =============================================================================
// EH3D-LAB-BRIDGE - src/config.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// SPDX-License-Identifier: GPL-3.0-or-later
//! The settings of the library. Every tuned value is a line of the settings file; a missing line keeps the conservative default.
//! There is no default tolerance: it is set after the bench has been characterised.

use crate::error::LbriError;

/// The settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// The most bytes a curve or record file may have.
    pub max_file_bytes: u64,
    /// The most points a curve may have.
    pub max_points: usize,
    /// The tolerance, in the unit of y, inside which a deviation is accepted. None: the comparison is reported but not judged.
    pub tolerance: Option<f64>,
    /// The coverage factor applied to the combined standard uncertainty.
    pub coverage_factor: f64,
    /// The uncertainty of the measured points that have none of their own, in the unit of y. None: unknown.
    pub measurement_uncertainty: Option<f64>,
    /// The uncertainty of the simulated curve, in the unit of y. None: unknown.
    pub simulation_uncertainty: Option<f64>,
    /// The smallest share (0 to 1) of the measured points that must lie inside the simulated curve for a comparison to be called within the tolerance; below it the verdict
    /// is inconclusive. 0 turns the check off.
    pub min_coverage: f64,
    /// A comparison that could not be judged (no tolerance, an unknown uncertainty, or an uncertainty too large to say) makes `compare` exit with 3
    /// instead of 0, so a script that only reads the exit code cannot take it for a pass. Off: such a comparison exits with 0, as it did before.
    pub exit_on_unjudged: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            max_file_bytes: 16 * 1024 * 1024,
            max_points: 1_000_000,
            tolerance: None,
            coverage_factor: 2.0,
            measurement_uncertainty: None,
            simulation_uncertainty: None,
            min_coverage: 0.9,
            exit_on_unjudged: true,
        }
    }
}

impl Config {
    /// Parse a settings file (`key = value` lines, `#` comments).
    pub fn parse(text: &str) -> Result<Config, LbriError> {
        let mut config = Config::default();
        // the byte order mark that some editors of Windows put at the start of a UTF-8 file is not part of the text
        for (index, raw) in text
            .strip_prefix('\u{feff}')
            .unwrap_or(text)
            .lines()
            .enumerate()
        {
            let line = index + 1;
            let raw = raw.trim();
            if raw.is_empty() || raw.starts_with('#') {
                continue;
            }
            let (key, value) = raw
                .split_once('=')
                .ok_or(LbriError::ConfigSyntax { line })?;
            let (key, value) = (key.trim(), value.trim());
            let bad = || LbriError::ConfigBadValue {
                line,
                key: key.to_string(),
            };
            let non_negative = |v: &str| -> Result<f64, LbriError> {
                let n: f64 = v.parse().map_err(|_| bad())?;
                if n.is_finite() && n >= 0.0 {
                    Ok(n)
                } else {
                    Err(bad())
                }
            };
            match key {
                "max_file_bytes" => {
                    let n: u64 = value.parse().map_err(|_| bad())?;
                    if n == 0 {
                        return Err(bad());
                    }
                    config.max_file_bytes = n;
                }
                "max_points" => {
                    let n: usize = value.parse().map_err(|_| bad())?;
                    if n == 0 {
                        return Err(bad());
                    }
                    config.max_points = n;
                }
                "tolerance" => config.tolerance = Some(non_negative(value)?),
                "measurement_uncertainty" => {
                    config.measurement_uncertainty = Some(non_negative(value)?)
                }
                "simulation_uncertainty" => {
                    config.simulation_uncertainty = Some(non_negative(value)?)
                }
                "min_coverage" => {
                    let n = non_negative(value)?;
                    if n > 1.0 {
                        return Err(bad());
                    }
                    config.min_coverage = n;
                }
                "exit_on_unjudged" => {
                    config.exit_on_unjudged = match value {
                        "yes" | "true" | "on" | "1" => true,
                        "no" | "false" | "off" | "0" => false,
                        _ => return Err(bad()),
                    }
                }
                "coverage_factor" => {
                    let n = non_negative(value)?;
                    if n < 1.0 {
                        return Err(bad());
                    }
                    config.coverage_factor = n;
                }
                _ => {
                    return Err(LbriError::ConfigUnknownKey {
                        line,
                        key: key.to_string(),
                    })
                }
            }
        }
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_limit_of_zero_bytes_is_refused_and_a_positive_one_is_kept() {
        assert!(matches!(
            Config::parse("# limit\nmax_file_bytes = 0\n"),
            Err(LbriError::ConfigBadValue { line: 2, .. })
        ));
        assert!(matches!(
            Config::parse("max_file_bytes = -5\n"),
            Err(LbriError::ConfigBadValue { line: 1, .. })
        ));
        assert_eq!(
            Config::parse("max_file_bytes = 4096\n")
                .unwrap()
                .max_file_bytes,
            4096
        );
    }

    #[test]
    fn there_is_no_default_tolerance() {
        let c = Config::parse("").unwrap();
        assert_eq!(c.tolerance, None);
        assert_eq!(c.coverage_factor, 2.0);
    }

    #[test]
    fn lines_change_values_and_bad_lines_are_refused() {
        let c = Config::parse("tolerance = 0.05\nmeasurement_uncertainty = 0.01\n").unwrap();
        assert_eq!(c.tolerance, Some(0.05));
        assert_eq!(c.measurement_uncertainty, Some(0.01));
        assert!(matches!(
            Config::parse("x\n"),
            Err(LbriError::ConfigSyntax { line: 1 })
        ));
        assert!(matches!(
            Config::parse("a = 1\n"),
            Err(LbriError::ConfigUnknownKey { line: 1, .. })
        ));
        for bad in [
            "tolerance = -1\n",
            "tolerance = nan\n",
            "coverage_factor = 0.5\n",
            "max_points = 0\n",
            "simulation_uncertainty = x\n",
            "min_coverage = 1.5\n",
            "exit_on_unjudged = maybe\n",
        ] {
            assert!(
                matches!(
                    Config::parse(bad),
                    Err(LbriError::ConfigBadValue { line: 1, .. })
                ),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn a_byte_order_mark_and_windows_line_ends_of_a_settings_file_are_read() {
        let c = Config::parse("\u{feff}tolerance = 0.5\r\ncoverage_factor = 3\r\n").unwrap();
        assert_eq!(c.tolerance, Some(0.5));
        assert_eq!(c.coverage_factor, 3.0);
        assert_eq!(Config::parse("\u{feff}").unwrap(), Config::default());
        assert!(Config::parse("tolerance = 1\n\u{feff}coverage_factor = 2\n").is_err());
    }

    #[test]
    fn the_numbers_of_the_settings_are_read_as_written_and_the_ranges_are_kept() {
        for good in [
            "tolerance = 0",
            "tolerance = 1e-3",
            "min_coverage = 1",
            "min_coverage = 0",
            "coverage_factor = 1",
            "measurement_uncertainty = 0",
        ] {
            assert!(Config::parse(&format!("{good}\n")).is_ok(), "{good}");
        }
        for bad in [
            "tolerance = -0.1",
            "tolerance = nan",
            "tolerance = inf",
            "tolerance = ",
            "min_coverage = 1.01",
            "coverage_factor = 0.99",
            "coverage_factor = 0",
            "simulation_uncertainty = -1",
            "max_points = 0",
            "max_points = 1.5",
            "max_file_bytes = -1",
            "exit_on_unjudged = maybe",
            "exit_on_unjudged = YES",
            "= 1",
        ] {
            assert!(Config::parse(&format!("{bad}\n")).is_err(), "{bad}");
        }
        assert!(
            !Config::parse("exit_on_unjudged = 0\n")
                .unwrap()
                .exit_on_unjudged
        );
        assert!(
            Config::parse("exit_on_unjudged = 1\n")
                .unwrap()
                .exit_on_unjudged
        );
    }
}
