// =============================================================================
// EH3D-LAB-BRIDGE - src/table.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// SPDX-License-Identifier: GPL-3.0-or-later
//! A table exported as delimited text, whose layout the person says: which columns are x and y, their units, the separator, the lines before the data and
//! whether numbers are written with a decimal comma.
//!
//! The quoting is that of RFC 4180 (a field in double quotes may hold the separator, and two quotes stand for one); a field over several lines is not read. No
//! layout of a maker is assumed or guessed, and nothing is taken from the text before the data.

use crate::config::Config;
use crate::curve::Curve;
use crate::error::LbriError;

/// A column of the table: by its place (from 1) or by its name in the line of names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Column {
    /// The place, from 1.
    Number(usize),
    /// The name, as the line of names writes it (spaces around it do not count).
    Name(String),
}

impl Column {
    /// A column from a word of the command line: a number is a place, any other text is a name.
    pub fn from_word(word: &str) -> Column {
        match word.parse::<usize>() {
            Ok(n) => Column::Number(n),
            Err(_) => Column::Name(word.trim().to_string()),
        }
    }
}

/// What the person says about a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The separator of the columns.
    pub delimiter: char,
    /// The lines before the line of names, or before the data when every column is a number. They are not read.
    pub skip: usize,
    /// The column of x.
    pub x: Column,
    /// The unit of x.
    pub x_unit: String,
    /// The column of y.
    pub y: Column,
    /// The unit of y.
    pub y_unit: String,
    /// The column of the standard uncertainty of y, in the unit of y.
    pub u: Option<Column>,
    /// Numbers are written `1,5`.
    pub decimal_comma: bool,
}

fn bad(line: usize, what: impl Into<String>) -> LbriError {
    LbriError::BadCurve {
        line,
        what: what.into(),
    }
}

/// The fields of one line.
fn fields(text: &str, delimiter: char, line: usize) -> Result<Vec<String>, LbriError> {
    let mut out = Vec::new();
    let mut field = String::new();
    let mut chars = text.chars().peekable();
    let mut quoted = false;
    // a field that was in quotes takes nothing more until the separator
    let mut closed = false;
    while let Some(c) = chars.next() {
        if quoted {
            if c != '"' {
                field.push(c);
            } else if chars.peek() == Some(&'"') {
                chars.next();
                field.push('"');
            } else {
                quoted = false;
                closed = true;
            }
        } else if c == delimiter {
            out.push(std::mem::take(&mut field));
            closed = false;
        } else if closed {
            if !c.is_whitespace() {
                return Err(bad(line, "text follows a closing quote"));
            }
        } else if c == '"' && field.trim().is_empty() {
            field.clear();
            quoted = true;
        } else {
            field.push(c);
        }
    }
    if quoted {
        return Err(bad(line, "a quote is not closed on its line"));
    }
    out.push(field);
    Ok(out)
}

fn unit(text: &str) -> Result<String, LbriError> {
    let text = text.trim();
    if text.is_empty() || text.contains([',', '[', ']']) || text.chars().any(char::is_control) {
        return Err(bad(
            0,
            "a unit is empty or holds a comma, a bracket or a control character",
        ));
    }
    Ok(text.to_string())
}

impl Layout {
    fn check(&self) -> Result<(), LbriError> {
        if !matches!(self.delimiter, ',' | ';' | '\t') {
            return Err(bad(0, "the separator is a comma, a semicolon or a tab"));
        }
        if self.decimal_comma && self.delimiter == ',' {
            return Err(bad(
                0,
                "a decimal comma needs another separator of the columns",
            ));
        }
        Ok(())
    }

    fn columns(&self) -> impl Iterator<Item = &Column> {
        [Some(&self.x), Some(&self.y), self.u.as_ref()]
            .into_iter()
            .flatten()
    }

    /// Read the curve of a table.
    pub fn curve(&self, text: &str, config: &Config) -> Result<Curve, LbriError> {
        self.check()?;
        let x_unit = unit(&self.x_unit)?;
        let y_unit = unit(&self.y_unit)?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut lines = text
            .lines()
            .enumerate()
            .skip(self.skip)
            .filter(|(_, l)| !l.trim().is_empty());
        let named = self.columns().any(|c| matches!(c, Column::Name(_)));
        let names = if named {
            let (i, header) = lines
                .next()
                .ok_or_else(|| bad(0, "there is no line of names"))?;
            Some((i + 1, fields(header, self.delimiter, i + 1)?))
        } else {
            None
        };
        let place = |column: &Column| -> Result<usize, LbriError> {
            match column {
                Column::Number(0) => Err(bad(0, "the columns are counted from 1")),
                Column::Number(n) => Ok(n - 1),
                Column::Name(name) => {
                    let Some((line, names)) = &names else {
                        return Err(bad(0, "there is no line of names"));
                    };
                    let mut found = names
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| n.trim() == name.as_str());
                    match (found.next(), found.next()) {
                        (Some((i, _)), None) => Ok(i),
                        (None, _) => Err(bad(*line, format!("no column is named `{name}`"))),
                        _ => Err(bad(*line, format!("two columns are named `{name}`"))),
                    }
                }
            }
        };
        let (at_x, at_y) = (place(&self.x)?, place(&self.y)?);
        let at_u = self.u.as_ref().map(place).transpose()?;
        let mut curve = Curve {
            x_unit,
            y_unit,
            x: Vec::new(),
            y: Vec::new(),
            u: at_u.map(|_| Vec::new()),
        };
        for (i, raw) in lines {
            let line = i + 1;
            if curve.x.len() >= config.max_points {
                return Err(LbriError::TooLarge {
                    what: "points of the curve",
                });
            }
            let row = fields(raw, self.delimiter, line)?;
            let number = |at: usize| -> Result<f64, LbriError> {
                let cell = row
                    .get(at)
                    .ok_or_else(|| bad(line, format!("the line has no column {}", at + 1)))?
                    .trim();
                let value: Option<f64> = if self.decimal_comma {
                    // with a decimal comma a point would be a separator of thousands, which is not read
                    (!cell.contains('.'))
                        .then(|| cell.replacen(',', ".", 1).parse().ok())
                        .flatten()
                } else {
                    cell.parse().ok()
                };
                match value {
                    Some(v) if v.is_finite() => Ok(v),
                    Some(_) => Err(bad(line, "a value is not finite")),
                    None => Err(bad(line, format!("`{cell}` is not a number"))),
                }
            };
            let (x, y) = (number(at_x)?, number(at_y)?);
            if curve.x.last().is_some_and(|&last| x <= last) {
                return Err(bad(line, format!("x = {x} does not increase")));
            }
            if let (Some(u), Some(at)) = (curve.u.as_mut(), at_u) {
                let v = number(at)?;
                if v < 0.0 {
                    return Err(bad(line, "an uncertainty is negative"));
                }
                u.push(v);
            }
            curve.x.push(x);
            curve.y.push(y);
        }
        if curve.x.is_empty() {
            return Err(bad(0, "the curve has no points"));
        }
        Ok(curve)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(x: &str, y: &str) -> Layout {
        Layout {
            delimiter: ',',
            skip: 0,
            x: Column::from_word(x),
            x_unit: "s".into(),
            y: Column::from_word(y),
            y_unit: "V".into(),
            u: None,
            decimal_comma: false,
        }
    }

    fn read(layout: &Layout, text: &str) -> Result<Curve, LbriError> {
        layout.curve(text, &Config::default())
    }

    #[test]
    fn columns_are_taken_by_name_or_by_place_after_the_lines_that_are_skipped() {
        let text = "Model;X\nDate;none\nTIME;\"CH;1\";CH2\n0;1,5;9\n1;2,5;9\n";
        let mut by_name = layout("TIME", "CH;1");
        by_name.delimiter = ';';
        by_name.skip = 2;
        by_name.decimal_comma = true;
        let curve = read(&by_name, text).unwrap();
        assert_eq!(curve.x, vec![0.0, 1.0]);
        assert_eq!(curve.y, vec![1.5, 2.5]);
        let mut by_place = by_name.clone();
        by_place.x = Column::Number(1);
        by_place.y = Column::Number(2);
        by_place.skip = 3;
        assert_eq!(read(&by_place, text).unwrap(), curve);
    }

    #[test]
    fn an_uncertainty_column_and_tabs_are_read() {
        let mut l = layout("t", "v");
        l.delimiter = '\t';
        l.u = Some(Column::Name("u".into()));
        let curve = read(&l, "\u{feff}t\tv\tu\r\n0\t1\t0.1\r\n\r\n1\t2\t0.2\r\n").unwrap();
        assert_eq!(curve.u, Some(vec![0.1, 0.2]));
        assert_eq!(
            Curve::from_csv(&curve.to_csv(), &Config::default()).unwrap(),
            curve
        );
    }

    #[test]
    fn quoted_fields_follow_the_rfc() {
        assert_eq!(
            fields(r#""a,b","say ""x""", c"#, ',', 1).unwrap(),
            vec!["a,b", "say \"x\"", " c"]
        );
        assert!(fields("\"open", ',', 1).is_err());
        assert!(fields("\"a\"b,1", ',', 1).is_err());
    }

    #[test]
    fn what_cannot_be_read_as_said_is_refused() {
        let l = layout("t", "v");
        for text in [
            "",
            "t,v\n",
            "a,b\n0,1\n",
            "t,v,v\n0,1,2\n",
            "t,v\n0\n",
            "t,v\n0,x\n",
            "t,v\n0,inf\n",
            "t,v\n1,1\n1,2\n",
        ] {
            assert!(read(&l, text).is_err(), "{text:?}");
        }
        let mut comma = l.clone();
        comma.decimal_comma = true;
        assert!(read(&comma, "t,v\n0,1\n").is_err());
        comma.delimiter = ';';
        assert!(read(&comma, "t;v\n0;1.5\n").is_err());
        for bad_unit in ["", " ", "a,b", "V]", "[V", "V\u{7}A"] {
            let mut l = l.clone();
            l.y_unit = bad_unit.into();
            assert!(read(&l, "t,v\n0,1\n").is_err(), "{bad_unit:?}");
        }
        assert!(read(&layout("0", "1"), "1,2\n").is_err());
        let mut pipe = l.clone();
        pipe.delimiter = '|';
        assert!(read(&pipe, "t|v\n0|1\n").is_err());
        assert!(matches!(
            layout("1", "2").curve(
                "0,1\n1,2\n",
                &Config {
                    max_points: 1,
                    ..Config::default()
                }
            ),
            Err(LbriError::TooLarge { .. })
        ));
    }
}
