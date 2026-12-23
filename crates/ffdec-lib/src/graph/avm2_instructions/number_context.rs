// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.abc.avm2.NumberContext`:
//! decimal128 number context (usage/precision/rounding).

/// Rounding mode: ceiling (Java `ROUND_CEILING`).
pub const ROUND_CEILING: i32 = 0;
/// Rounding mode: up (Java `ROUND_UP`).
pub const ROUND_UP: i32 = 1;
/// Rounding mode: half up (Java `ROUND_HALF_UP`).
pub const ROUND_HALF_UP: i32 = 2;
/// Rounding mode: half even (Java `ROUND_HALF_EVEN`).
pub const ROUND_HALF_EVEN: i32 = 3;
/// Rounding mode: half down (Java `ROUND_HALF_DOWN`).
pub const ROUND_HALF_DOWN: i32 = 4;
/// Rounding mode: down (Java `ROUND_DOWN`).
pub const ROUND_DOWN: i32 = 5;
/// Rounding mode: floor (Java `ROUND_FLOOR`).
pub const ROUND_FLOOR: i32 = 6;

/// Usage mode: Number (Java `USE_NUMBER`).
pub const USE_NUMBER: i32 = 0;
/// Usage mode: decimal (Java `USE_DECIMAL`).
pub const USE_DECIMAL: i32 = 1;
/// Usage mode: double (Java `USE_DOUBLE`).
pub const USE_DOUBLE: i32 = 2;
/// Usage mode: int (Java `USE_INT`).
pub const USE_INT: i32 = 3;
/// Usage mode: uint (Java `USE_UINT`).
pub const USE_UINT: i32 = 4;

const USAGE_NAMES: [&str; 5] = ["Number", "decimal", "double", "int", "uint"];
const ROUNDING_NAMES: [&str; 7] = [
    "CEILING",
    "UP",
    "HALF_UP",
    "HALF_EVEN",
    "HALF_DOWN",
    "DOWN",
    "FLOOR",
];

/// Number context (Java `NumberContext`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberContext {
    usage: i32,
    precision: i32,
    rounding: i32,
}

impl Default for NumberContext {
    fn default() -> Self {
        Self {
            usage: USE_NUMBER,
            precision: 34,
            rounding: ROUND_HALF_EVEN,
        }
    }
}

impl NumberContext {
    /// Creates from parts (Java constructor).
    #[must_use]
    pub fn new(usage: i32, precision: i32, rounding: i32) -> Self {
        Self {
            usage,
            precision,
            rounding,
        }
    }

    /// Creates from a packed parameter (Java constructor):
    /// usage = bits 0..3, rounding = bits 3..6, precision =
    /// bits 6+ (0 means 34 for Number/decimal).
    #[must_use]
    pub fn from_param(param: i32) -> Self {
        let usage = param & 7;
        let rounding = (param >> 3) & 7;
        let mut precision = param >> 6;
        if (usage == USE_NUMBER || usage == USE_DECIMAL) && precision == 0 {
            precision = 34;
        }
        Self {
            usage,
            precision,
            rounding,
        }
    }

    /// Sets usage (Java `setUsage`; out of range resets).
    pub fn set_usage(&mut self, usage: i32) {
        if usage >= i32::try_from(USAGE_NAMES.len()).unwrap_or(i32::MAX) || usage < 0 {
            self.usage = USE_NUMBER;
            return;
        }
        self.usage = usage;
    }

    /// Usage (Java `getUsage`).
    #[must_use]
    pub fn get_usage(&self) -> i32 {
        self.usage
    }

    /// Precision (Java `getPrecision`).
    #[must_use]
    pub fn get_precision(&self) -> i32 {
        self.precision
    }

    /// Sets precision, capped at 34 (Java `setPrecision`).
    pub fn set_precision(&mut self, precision: i32) {
        self.precision = if precision > 34 { 34 } else { precision };
    }

    /// Sets rounding (Java `setRounding`; out of range resets).
    pub fn set_rounding(&mut self, rounding: i32) {
        if rounding >= i32::try_from(ROUNDING_NAMES.len()).unwrap_or(i32::MAX) || rounding < 0 {
            self.rounding = ROUND_HALF_EVEN;
            return;
        }
        self.rounding = rounding;
    }

    /// Rounding (Java `getRounding`).
    #[must_use]
    pub fn get_rounding(&self) -> i32 {
        self.rounding
    }

    /// Packs to a parameter (Java `toParam`).
    #[must_use]
    pub fn to_param(&self) -> i32 {
        let mut ret = self.usage;
        if self.usage == USE_NUMBER || self.usage == USE_DECIMAL {
            ret |= self.rounding << 3;
            if self.precision < 34 {
                ret |= self.precision << 6;
            }
        }
        ret
    }

    /// Usage name (Java `usageToName`).
    #[must_use]
    pub fn usage_to_name(usage: i32) -> &'static str {
        if usage >= i32::try_from(USAGE_NAMES.len()).unwrap_or(i32::MAX) || usage < 0 {
            return "Number";
        }
        USAGE_NAMES[usize::try_from(usage).unwrap_or(0)]
    }

    /// Rounding name (Java `roundingToName`).
    #[must_use]
    pub fn rounding_to_name(rounding: i32) -> &'static str {
        if rounding >= i32::try_from(ROUNDING_NAMES.len()).unwrap_or(i32::MAX) || rounding < 0 {
            return "HALF_EVEN";
        }
        ROUNDING_NAMES[usize::try_from(rounding).unwrap_or(0)]
    }

    /// Whether this is the default context (Java `isDefault`).
    #[must_use]
    pub fn is_default(&self) -> bool {
        self.usage == USE_NUMBER && self.precision == 34
    }
}

impl std::fmt::Display for NumberContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "NumberContext({}", Self::usage_to_name(self.usage))?;
        if self.usage == USE_NUMBER || self.usage == USE_DECIMAL {
            write!(f, ",{}", Self::rounding_to_name(self.rounding))?;
            if self.precision < 34 {
                write!(f, ",{}", self.precision)?;
            }
        }
        write!(f, ")")
    }
}
