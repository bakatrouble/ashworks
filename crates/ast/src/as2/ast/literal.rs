//! Numeric literals: parsed value plus raw source spelling.
//!
//! The parser used to keep only the `f64`/`i32` value, losing the
//! spelling (`0x10`, `010`, `1.0e3`, `.5`) a printer needs to re-emit
//! the literal verbatim. [`IntLit`]/[`FloatLit`] carry both; hand-built
//! literals get a canonical spelling from the value. `Debug` prints
//! the value only (the historic Rascal-oracle dump shape) and
//! `Serialize` emits the bare value, so numbering/redesign does not
//! perturb oracle fixtures or serialized forms.

use serde::{Serialize, Serializer};
use std::fmt;

/// Integer literal: `i32` value plus raw spelling.
#[derive(Clone, PartialEq)]
pub struct IntLit {
    pub value: i32,
    pub raw: String,
}

impl IntLit {
    /// Canonical literal for a synthesized value (`raw` is the
    /// decimal spelling).
    #[must_use]
    pub fn new(value: i32) -> Self {
        Self {
            value,
            raw: value.to_string(),
        }
    }

    /// Literal with an explicit spelling (parser output; the value
    /// must be the number the spelling denotes).
    #[must_use]
    pub fn with_raw(value: i32, raw: impl Into<String>) -> Self {
        Self {
            value,
            raw: raw.into(),
        }
    }

    /// Parse raw spelling (hex-aware `i32`, upstream `integer_of`).
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let value = if let Some(hex) = raw.strip_prefix("0x") {
            i32::from_str_radix(hex, 16).ok()?
        } else {
            raw.parse::<i32>().ok()?
        };
        Some(Self::with_raw(value, raw.to_owned()))
    }
}

impl fmt::Debug for IntLit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.value)
    }
}

impl Serialize for IntLit {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_i32(self.value)
    }
}

/// Float literal: `f64` value plus raw spelling.
#[derive(Clone, PartialEq)]
pub struct FloatLit {
    pub value: f64,
    pub raw: String,
}

impl FloatLit {
    /// Canonical literal for a synthesized value (`raw` is the
    /// shortest round-trip spelling, e.g. `5.0`, `1e-10`).
    #[must_use]
    pub fn new(value: f64) -> Self {
        Self {
            value,
            raw: format!("{value:?}"),
        }
    }

    /// Literal with an explicit spelling (parser output).
    #[must_use]
    pub fn with_raw(value: f64, raw: impl Into<String>) -> Self {
        Self {
            value,
            raw: raw.into(),
        }
    }

    /// Parse raw spelling (hex-aware `f64`, upstream `float_of`).
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let value = if let Some(hex) = raw.strip_prefix("0x") {
            f64::from(u32::from_str_radix(hex, 16).ok()?)
        } else {
            raw.parse::<f64>().ok()?
        };
        Some(Self::with_raw(value, raw.to_owned()))
    }
}

impl fmt::Debug for FloatLit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.value)
    }
}

impl Serialize for FloatLit {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_f64(self.value)
    }
}
