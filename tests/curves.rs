// =============================================================================
// EH3D-LAB-BRIDGE - tests/curves.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Properties of the reading, the interpolation and the comparison of curves, with a fixed seed, and the refusal of hostile files. The curves are made by the
//! tests; no instrument has written any of them.

use eh3d_lab_bridge::compare::{compare, Verdict};
use eh3d_lab_bridge::config::Config;
use eh3d_lab_bridge::curve::Curve;
use eh3d_lab_bridge::error::LbriError;

/// A small generator with a fixed seed, so a failure can be repeated.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * ((self.next() % 1_000_001) as f64 / 1_000_000.0)
    }
}

fn curve_of(x: Vec<f64>, y: Vec<f64>, u: Option<Vec<f64>>) -> Curve {
    Curve {
        x_unit: "s".into(),
        y_unit: "V".into(),
        x,
        y,
        u,
    }
}

fn random_curve(rng: &mut Seeded, with_u: bool) -> Curve {
    let n = 2 + (rng.next() % 30) as usize;
    let mut x = Vec::new();
    let mut at = rng.between(-5.0, 5.0);
    for _ in 0..n {
        x.push(at);
        at += rng.between(0.001, 2.0);
    }
    let y = (0..n).map(|_| rng.between(-10.0, 10.0)).collect();
    let u = with_u.then(|| (0..n).map(|_| rng.between(0.0, 0.5)).collect());
    curve_of(x, y, u)
}

fn read(text: &str) -> Result<Curve, LbriError> {
    Curve::from_csv(text, &Config::default())
}

#[test]
fn a_curve_written_and_read_again_is_the_same_curve() {
    let mut rng = Seeded(0x1AB_0001);
    for round in 0..100 {
        let curve = random_curve(&mut rng, round % 2 == 0);
        let again = read(&curve.to_csv()).unwrap();
        assert_eq!(again, curve, "round {round}");
        assert_eq!(again.to_csv(), curve.to_csv());
    }
}

#[test]
fn the_interpolation_of_a_straight_line_is_exact_inside_and_nothing_outside() {
    let mut rng = Seeded(0x1AB_0002);
    for round in 0..100 {
        let (a, b) = (rng.between(-5.0, 5.0), rng.between(-5.0, 5.0));
        let mut line = random_curve(&mut rng, false);
        line.y = line.x.iter().map(|x| a * x + b).collect();
        let (first, last) = (line.x[0], *line.x.last().unwrap());
        for _ in 0..20 {
            let x = rng.between(first, last);
            let expected = a * x + b;
            let got = line
                .at(x)
                .unwrap_or_else(|| panic!("round {round}: {x} inside"));
            assert!(
                (got - expected).abs() <= 1e-9 * expected.abs().max(1.0),
                "round {round}: {got} / {expected}"
            );
        }
        assert_eq!(line.at(first), Some(a * first + b));
        assert!(line.at(first - 1e-6).is_none(), "round {round}");
        assert!(line.at(last + 1e-6).is_none(), "round {round}");
        assert!(line.at(f64::NAN).is_none());
        assert!(line.at(f64::INFINITY).is_none());
        assert!(line.at(f64::NEG_INFINITY).is_none());
    }
}

#[test]
fn the_interpolated_value_is_always_between_its_two_neighbours() {
    let mut rng = Seeded(0x1AB_0003);
    for round in 0..100 {
        let curve = random_curve(&mut rng, false);
        for _ in 0..30 {
            let x = rng.between(curve.x[0], *curve.x.last().unwrap());
            let value = curve.at(x).unwrap();
            let hi = curve.x.partition_point(|&v| v < x).min(curve.x.len() - 1);
            let lo = hi.saturating_sub(1);
            let (low, high) = (curve.y[lo].min(curve.y[hi]), curve.y[lo].max(curve.y[hi]));
            assert!(
                value >= low - 1e-12 && value <= high + 1e-12,
                "round {round}: {value} not in {low}..{high}"
            );
        }
    }
}

#[test]
fn a_curve_with_a_single_point_gives_that_point_and_nothing_else() {
    let c = read("x[s],y[V]\n2,5\n").unwrap();
    assert_eq!(c.at(2.0), Some(5.0));
    assert!(c.at(2.0000001).is_none());
    assert!(c.at(1.9999999).is_none());
}

#[test]
fn a_curve_compared_with_itself_has_no_deviation() {
    let mut rng = Seeded(0x1AB_0004);
    for round in 0..100 {
        let curve = random_curve(&mut rng, round % 2 == 1);
        let c = compare(&curve, &curve, &Config::default()).unwrap();
        assert_eq!(c.points.len(), curve.x.len(), "round {round}");
        assert_eq!(c.outside_range, 0);
        assert_eq!(c.coverage, 1.0);
        assert_eq!(c.max_abs_deviation, Some(0.0));
        assert_eq!(c.rms_deviation, Some(0.0));
        assert!(c.points.iter().all(|p| p.deviation == 0.0));
    }
}

#[test]
fn a_constant_offset_is_recovered_at_every_point() {
    let mut rng = Seeded(0x1AB_0005);
    for round in 0..100 {
        let simulated = random_curve(&mut rng, false);
        let offset = rng.between(-3.0, 3.0);
        let mut measured = simulated.clone();
        measured.y = measured.y.iter().map(|y| y + offset).collect();
        let c = compare(&measured, &simulated, &Config::default()).unwrap();
        for p in &c.points {
            assert!((p.deviation - offset).abs() <= 1e-9, "round {round}");
        }
        assert!(
            (c.rms_deviation.unwrap() - offset.abs()).abs() <= 1e-9,
            "round {round}"
        );
        assert!(
            (c.max_abs_deviation.unwrap() - offset.abs()).abs() <= 1e-9,
            "round {round}"
        );
    }
}

#[test]
fn points_outside_the_simulated_curve_are_counted_and_never_compared() {
    let sim = read("x[s],y[V]\n0,0\n10,10\n").unwrap();
    let meas = read("x[s],y[V]\n-1,0\n1,1\n5,5\n11,11\n").unwrap();
    let c = compare(&meas, &sim, &Config::default()).unwrap();
    assert_eq!((c.points.len(), c.outside_range), (2, 2));
    assert_eq!(c.coverage, 0.5);
    // nothing is inside: no deviation and an inconclusive verdict
    let far = read("x[s],y[V]\n20,1\n30,2\n").unwrap();
    let c = compare(&far, &sim, &Config::default()).unwrap();
    assert!(c.points.is_empty());
    assert_eq!(
        (c.max_abs_deviation, c.rms_deviation, c.coverage),
        (None, None, 0.0)
    );
    assert_eq!(c.verdict, Verdict::Inconclusive);
}

#[test]
fn a_comparison_of_other_units_is_refused() {
    let a = read("x[s],y[V]\n0,0\n1,1\n").unwrap();
    let b = read("x[ms],y[V]\n0,0\n1,1\n").unwrap();
    let c = read("x[s],y[A]\n0,0\n1,1\n").unwrap();
    assert!(matches!(
        compare(&a, &b, &Config::default()),
        Err(LbriError::UnitMismatch { .. })
    ));
    assert!(matches!(
        compare(&a, &c, &Config::default()),
        Err(LbriError::UnitMismatch { .. })
    ));
}

/// The verdict of one point as the rules of the format say, written again here from the sentences of the documentation.
fn expected(deviation: f64, u_meas: f64, u_sim: f64, k: f64, tolerance: f64) -> Verdict {
    let expanded = k * (u_meas * u_meas + u_sim * u_sim).sqrt();
    let d = deviation.abs();
    if d + expanded <= tolerance {
        Verdict::Within
    } else if d - expanded > tolerance {
        Verdict::Outside
    } else {
        Verdict::Inconclusive
    }
}

#[test]
fn the_verdict_of_a_point_follows_the_deviation_the_uncertainty_and_the_tolerance() {
    let mut rng = Seeded(0x1AB_0006);
    for round in 0..300 {
        let (u_meas, u_sim) = (rng.between(0.0, 0.3), rng.between(0.0, 0.3));
        let k = rng.between(1.0, 3.0);
        let tolerance = rng.between(0.05, 1.0);
        let deviation = rng.between(-1.5, 1.5);
        let config = Config {
            tolerance: Some(tolerance),
            coverage_factor: k,
            measurement_uncertainty: Some(u_meas),
            simulation_uncertainty: Some(u_sim),
            ..Config::default()
        };
        let sim = read("x[s],y[V]\n0,0\n10,0\n").unwrap();
        let mut meas = read("x[s],y[V]\n5,0\n").unwrap();
        meas.y = vec![deviation];
        let c = compare(&meas, &sim, &config).unwrap();
        assert_eq!(c.points.len(), 1);
        assert_eq!(
            c.points[0].verdict,
            expected(deviation, u_meas, u_sim, k, tolerance),
            "round {round}"
        );
        // with one point the verdict of the whole is the verdict of the point
        assert_eq!(c.verdict, c.points[0].verdict, "round {round}");
    }
}

#[test]
fn without_a_tolerance_or_with_an_unknown_uncertainty_nothing_is_judged() {
    let sim = read("x[s],y[V]\n0,0\n10,0\n").unwrap();
    let meas = read("x[s],y[V]\n5,0.1\n").unwrap();
    // no tolerance
    let config = Config {
        tolerance: None,
        measurement_uncertainty: Some(0.01),
        simulation_uncertainty: Some(0.01),
        ..Config::default()
    };
    assert_eq!(
        compare(&meas, &sim, &config).unwrap().verdict,
        Verdict::NotJudged
    );
    // a tolerance but an uncertainty nobody knows
    let config = Config {
        tolerance: Some(1.0),
        measurement_uncertainty: Some(0.01),
        simulation_uncertainty: None,
        ..Config::default()
    };
    assert_eq!(
        compare(&meas, &sim, &config).unwrap().verdict,
        Verdict::NotJudged
    );
    // the default settings have no tolerance: nothing is judged by default
    assert_eq!(
        compare(&meas, &sim, &Config::default()).unwrap().verdict,
        Verdict::NotJudged
    );
}

#[test]
fn too_few_compared_points_make_a_fitting_curve_inconclusive() {
    let sim = read("x[s],y[V]\n0,0\n10,0\n").unwrap();
    let meas = read("x[s],y[V]\n1,0\n2,0\n20,0\n30,0\n").unwrap();
    let config = Config {
        tolerance: Some(1.0),
        measurement_uncertainty: Some(0.0),
        simulation_uncertainty: Some(0.0),
        min_coverage: 0.75,
        ..Config::default()
    };
    // half of the points are inside: every point that was compared fits, but the curve is not said to fit
    assert_eq!(
        compare(&meas, &sim, &config).unwrap().verdict,
        Verdict::Inconclusive
    );
    let enough = Config {
        min_coverage: 0.5,
        ..config.clone()
    };
    assert_eq!(
        compare(&meas, &sim, &enough).unwrap().verdict,
        Verdict::Within
    );
    let off = Config {
        min_coverage: 0.0,
        ..config
    };
    assert_eq!(compare(&meas, &sim, &off).unwrap().verdict, Verdict::Within);
}

#[test]
fn one_point_outside_the_tolerance_makes_the_whole_comparison_outside() {
    let sim = read("x[s],y[V]\n0,0\n10,0\n").unwrap();
    let meas = read("x[s],y[V]\n1,0\n2,0\n3,5\n4,0\n").unwrap();
    let config = Config {
        tolerance: Some(1.0),
        measurement_uncertainty: Some(0.0),
        simulation_uncertainty: Some(0.0),
        ..Config::default()
    };
    let c = compare(&meas, &sim, &config).unwrap();
    assert_eq!(c.verdict, Verdict::Outside);
    assert_eq!(c.max_abs_deviation, Some(5.0));
    assert_eq!(c.max_abs_deviation_at, Some(3.0));
}

#[test]
fn a_file_that_does_not_follow_the_format_is_refused_with_its_line() {
    let cases = [
        ("", 0),
        ("\n\n", 0),
        ("x[s],y[V]\n", 0),
        ("x[s]\n0\n", 1),
        ("x[s],y[V],u[V],extra[V]\n0,0,0,0\n", 1),
        ("x,y\n0,0\n", 1),
        ("x[],y[V]\n0,0\n", 1),
        ("x[s],y[V],u[A]\n0,0,0\n", 1),
        ("x[s];y[V]\n0;0\n", 1),
        ("x[s]\ty[V]\n0\t0\n", 1),
        ("x[s],y[V]\n0,0\n0,1\n", 3),
        ("x[s],y[V]\n1,0\n0,1\n", 3),
        ("x[s],y[V]\n0,abc\n", 2),
        ("x[s],y[V]\n0,1,2\n", 2),
        ("x[s],y[V]\n0\n", 2),
        ("x[s],y[V]\n0,nan\n", 2),
        ("x[s],y[V]\n0,inf\n", 2),
        ("x[s],y[V]\n0,-inf\n", 2),
        ("x[s],y[V]\n0,1e999\n", 2),
        ("x[s],y[V],u[V]\n0,0,-0.1\n", 2),
    ];
    for (text, line) in cases {
        match read(text) {
            Err(LbriError::BadCurve { line: got, .. }) => {
                if line != 0 {
                    assert_eq!(got, line, "{text:?}");
                }
            }
            other => panic!("{text:?}: {other:?}"),
        }
    }
}

#[test]
fn a_byte_order_mark_blank_lines_and_spaces_are_accepted() {
    let c = read("\u{feff}x[s],y[V]\n\n 0 , 1 \n\n2,3\n").unwrap();
    assert_eq!((c.x.clone(), c.y.clone()), (vec![0.0, 2.0], vec![1.0, 3.0]));
}

#[test]
fn the_limit_of_points_holds_on_both_sides() {
    let mut text = String::from("x[s],y[V]\n");
    for i in 0..10 {
        text.push_str(&format!("{i},0\n"));
    }
    let exact = Config {
        max_points: 10,
        ..Config::default()
    };
    assert!(Curve::from_csv(&text, &exact).is_ok());
    let one_less = Config {
        max_points: 9,
        ..Config::default()
    };
    assert!(matches!(
        Curve::from_csv(&text, &one_less),
        Err(LbriError::TooLarge { .. })
    ));
}

#[test]
fn numbers_at_the_edge_of_the_range_are_read_and_compared_without_overflow() {
    let c = read("x[s],y[V]\n-1e300,-1e300\n1e300,1e300\n").unwrap();
    // the weight of a point halfway is computed without the difference of the two extremes overflowing
    let middle = c.at(0.0).unwrap();
    assert!(middle.is_finite() && middle.abs() <= 1e300, "{middle}");
    assert_eq!(c.at(-1e300), Some(-1e300));
    assert_eq!(c.at(1e300), Some(1e300));
    let tiny = read("x[s],y[V]\n0,0\n1e-300,1e-300\n").unwrap();
    assert!(tiny.at(5e-301).is_some());
}
