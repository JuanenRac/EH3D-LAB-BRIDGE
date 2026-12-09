// =============================================================================
// EH3D-LAB-BRIDGE - src/error.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// SPDX-License-Identifier: GPL-3.0-or-later
//! The typed errors of the library. Nothing panics on bad input: every refusal is one of these.

use crate::Code;
use std::path::PathBuf;

/// Everything that can go wrong while reading input or comparing.
#[derive(Debug, thiserror::Error)]
pub enum LbriError {
    /// The configuration has a line that is not `key = value`.
    #[error("configuration line {line}: expected `key = value`")]
    ConfigSyntax {
        /// 1-based line number.
        line: usize,
    },
    /// The configuration names a key this version does not know.
    #[error("configuration line {line}: unknown key `{key}`")]
    ConfigUnknownKey {
        /// 1-based line number.
        line: usize,
        /// The key as written.
        key: String,
    },
    /// The configuration value cannot be used.
    #[error("configuration line {line}: bad value for `{key}`")]
    ConfigBadValue {
        /// 1-based line number.
        line: usize,
        /// The key as written.
        key: String,
    },
    /// The settings file holds bytes that are not UTF-8 text.
    #[error("the settings file is not UTF-8 text")]
    ConfigNotText,
    /// A curve file does not follow the defined format.
    #[error("{code} line {line}: {what}", code = Code::BadCurve.as_str())]
    BadCurve {
        /// 1-based line number (0 when it is about the file as a whole).
        line: usize,
        /// What is wrong.
        what: String,
    },
    /// The two curves do not use the same units.
    #[error("{code}: {what}", code = Code::UnitMismatch.as_str())]
    UnitMismatch {
        /// Which units differ.
        what: String,
    },
    /// A record is not valid JSON of the expected shape.
    #[error("the record cannot be read: {0}")]
    BadJson(String),
    /// A bound of the configuration was exceeded.
    #[error("limit exceeded: {what}")]
    TooLarge {
        /// Which bound.
        what: &'static str,
    },
    /// A file could not be read.
    #[error("cannot read {path}: {source}")]
    Io {
        /// The path that failed (as given by the caller).
        path: PathBuf,
        /// The operating system error.
        #[source]
        source: std::io::Error,
    },
}
