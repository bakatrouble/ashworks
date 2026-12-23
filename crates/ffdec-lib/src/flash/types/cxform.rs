// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.CXFORM`
//! (fields + conditional getters; Java extends
//! `ColorTransform`, whose alpha getters keep the
//! base defaults 0/256).

use crate::flash::types::color_transform::ColorTransformHashInputs;
use crate::flash::types::color_transform::FormatColorTransformInputs;
use crate::flash::types::filters::filtering::ColorEffectInputs;
use std::fmt;

use super::color_transform::{ColorTransform, color_transform_hash, format_color_transform};

/// CXFORM color transform (Java `CXFORM`).
#[derive(Debug, Clone, Default)]
pub struct Cxform {
    /// Has color addition values (Java
    /// `hasAddTerms`).
    pub has_add_terms: bool,
    /// Has color multiply values (Java
    /// `hasMultTerms`).
    pub has_mult_terms: bool,
    /// Number of bits (Java `nbits`, calculated).
    pub nbits: i32,
    /// Red multiply term (Java `redMultTerm`).
    pub red_mult_term: i32,
    /// Green multiply term (Java `greenMultTerm`).
    pub green_mult_term: i32,
    /// Blue multiply term (Java `blueMultTerm`).
    pub blue_mult_term: i32,
    /// Red addition term (Java `redAddTerm`).
    pub red_add_term: i32,
    /// Green addition term (Java `greenAddTerm`).
    pub green_add_term: i32,
    /// Blue addition term (Java `blueAddTerm`).
    pub blue_add_term: i32,
}

impl Cxform {
    /// From a base transform (Java
    /// `CXFORM(ColorTransform)` constructor; the
    /// upstream `!= 255` multiply test is preserved
    /// as written).
    #[must_use]
    pub fn from_color_transform(color_transform: &ColorTransform) -> Self {
        let red_mult_term = color_transform.get_red_multi();
        let green_mult_term = color_transform.get_green_multi();
        let blue_mult_term = color_transform.get_blue_multi();
        let red_add_term = color_transform.get_red_add();
        let green_add_term = color_transform.get_green_add();
        let blue_add_term = color_transform.get_blue_add();
        Self {
            has_add_terms: red_add_term != 0 || green_add_term != 0 || blue_add_term != 0,
            has_mult_terms: red_mult_term != 255 || green_mult_term != 255 || blue_mult_term != 255,
            nbits: 0,
            red_mult_term,
            green_mult_term,
            blue_mult_term,
            red_add_term,
            green_add_term,
            blue_add_term,
        }
    }

    /// Red addition (Java `getRedAdd` override).
    #[must_use]
    pub const fn get_red_add(&self) -> i32 {
        if self.has_add_terms {
            self.red_add_term
        } else {
            0
        }
    }

    /// Green addition (Java `getGreenAdd`).
    #[must_use]
    pub const fn get_green_add(&self) -> i32 {
        if self.has_add_terms {
            self.green_add_term
        } else {
            0
        }
    }

    /// Blue addition (Java `getBlueAdd`).
    #[must_use]
    pub const fn get_blue_add(&self) -> i32 {
        if self.has_add_terms {
            self.blue_add_term
        } else {
            0
        }
    }

    /// Alpha addition (Java base default 0).
    #[must_use]
    pub const fn get_alpha_add(&self) -> i32 {
        0
    }

    /// Red multiplier (Java `getRedMulti`).
    #[must_use]
    pub const fn get_red_multi(&self) -> i32 {
        if self.has_mult_terms {
            self.red_mult_term
        } else {
            256
        }
    }

    /// Green multiplier (Java `getGreenMulti`).
    #[must_use]
    pub const fn get_green_multi(&self) -> i32 {
        if self.has_mult_terms {
            self.green_mult_term
        } else {
            256
        }
    }

    /// Blue multiplier (Java `getBlueMulti`).
    #[must_use]
    pub const fn get_blue_multi(&self) -> i32 {
        if self.has_mult_terms {
            self.blue_mult_term
        } else {
            256
        }
    }

    /// Alpha multiplier (Java base default 256).
    #[must_use]
    pub const fn get_alpha_multi(&self) -> i32 {
        256
    }

    /// Applies to a packed ARGB int (Java
    /// inherited `ColorTransform.apply(int)` with
    /// this subclass's overridden getters,
    /// ColorTransform.java:64-66 via
    /// `Filtering.colorEffect`).
    #[must_use]
    pub fn apply_int(&self, color: i32) -> i32 {
        super::filters::filtering::color_effect(
            self.get_alpha_multi(),
            &ColorEffectInputs {
                rgb: color,
                red_add: self.get_red_add(),
                green_add: self.get_green_add(),
                blue_add: self.get_blue_add(),
                alpha_add: self.get_alpha_add(),
                red_mult: self.get_red_multi(),
                green_mult: self.get_green_multi(),
                blue_mult: self.get_blue_multi(),
            },
        )
    }

    /// Java `hashCode` over the eight getters.
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        color_transform_hash(&ColorTransformHashInputs {
            red_add: self.get_red_add(),
            green_add: self.get_green_add(),
            blue_add: self.get_blue_add(),
            alpha_add: self.get_alpha_add(),
            red_multi: self.get_red_multi(),
            green_multi: self.get_green_multi(),
            blue_multi: self.get_blue_multi(),
            alpha_multi: self.get_alpha_multi(),
        })
    }
}

impl PartialEq for Cxform {
    fn eq(&self, other: &Self) -> bool {
        self.get_red_add() == other.get_red_add()
            && self.get_green_add() == other.get_green_add()
            && self.get_blue_add() == other.get_blue_add()
            && self.get_alpha_add() == other.get_alpha_add()
            && self.get_red_multi() == other.get_red_multi()
            && self.get_green_multi() == other.get_green_multi()
            && self.get_blue_multi() == other.get_blue_multi()
            && self.get_alpha_multi() == other.get_alpha_multi()
    }
}

impl Eq for Cxform {}

impl fmt::Display for Cxform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&format_color_transform(&FormatColorTransformInputs {
            red_add: self.get_red_add(),
            green_add: self.get_green_add(),
            blue_add: self.get_blue_add(),
            alpha_add: self.get_alpha_add(),
            red_multi: self.get_red_multi(),
            green_multi: self.get_green_multi(),
            blue_multi: self.get_blue_multi(),
            alpha_multi: self.get_alpha_multi(),
        }))
    }
}
