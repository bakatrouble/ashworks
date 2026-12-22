// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.CXFORMWITHALPHA`
//! (fields + conditional getters; the default
//! constructor initializes the multiply terms to
//! 256 upstream).

use crate::flash::types::color_transform::ColorTransformHashArgs;
use crate::flash::types::color_transform::FormatColorTransformArgs;
use crate::flash::types::filters::filtering::ColorEffectArgs;
use std::fmt;

use super::color_transform::{ColorTransform, color_transform_hash, format_color_transform};
use super::cxform::Cxform;
use crate::flash::types::grad_record::GradRecord;
use crate::flash::types::rgba::Rgba;

/// CXFORMWITHALPHA color transform (Java
/// `CXFORMWITHALPHA`).
#[derive(Debug, Clone)]
pub struct CxformWithAlpha {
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
    /// Alpha multiply term (Java `alphaMultTerm`).
    pub alpha_mult_term: i32,
    /// Red addition term (Java `redAddTerm`).
    pub red_add_term: i32,
    /// Green addition term (Java `greenAddTerm`).
    pub green_add_term: i32,
    /// Blue addition term (Java `blueAddTerm`).
    pub blue_add_term: i32,
    /// Alpha addition term (Java `alphaAddTerm`).
    pub alpha_add_term: i32,
}

impl CxformWithAlpha {
    /// Fresh transform (Java no-arg constructor:
    /// multiply terms 256).
    #[must_use]
    pub fn new() -> Self {
        Self {
            has_add_terms: false,
            has_mult_terms: false,
            nbits: 0,
            red_mult_term: 256,
            green_mult_term: 256,
            blue_mult_term: 256,
            alpha_mult_term: 256,
            red_add_term: 0,
            green_add_term: 0,
            blue_add_term: 0,
            alpha_add_term: 0,
        }
    }

    /// From a CXFORM (Java
    /// `CXFORMWITHALPHA(CXFORM)` constructor:
    /// alpha terms reset to add 0 / multi 256,
    /// flags left false upstream).
    #[must_use]
    pub fn from_cxform(cxform: &Cxform) -> Self {
        Self {
            has_add_terms: false,
            has_mult_terms: false,
            nbits: 0,
            red_mult_term: cxform.red_mult_term,
            green_mult_term: cxform.green_mult_term,
            blue_mult_term: cxform.blue_mult_term,
            alpha_mult_term: 256,
            red_add_term: cxform.red_add_term,
            green_add_term: cxform.green_add_term,
            blue_add_term: cxform.blue_add_term,
            alpha_add_term: 0,
        }
    }

    /// From a base transform (Java
    /// `CXFORMWITHALPHA(ColorTransform)`; the
    /// upstream `!= 255` multiply test preserved).
    #[must_use]
    pub fn from_color_transform(color_transform: &ColorTransform) -> Self {
        let red_mult_term = color_transform.get_red_multi();
        let green_mult_term = color_transform.get_green_multi();
        let blue_mult_term = color_transform.get_blue_multi();
        let alpha_mult_term = color_transform.get_alpha_multi();
        let red_add_term = color_transform.get_red_add();
        let green_add_term = color_transform.get_green_add();
        let blue_add_term = color_transform.get_blue_add();
        let alpha_add_term = color_transform.get_alpha_add();
        Self {
            has_add_terms: red_add_term != 0
                || green_add_term != 0
                || blue_add_term != 0
                || alpha_add_term != 0,
            has_mult_terms: red_mult_term != 255
                || green_mult_term != 255
                || blue_mult_term != 255
                || alpha_mult_term != 255,
            nbits: 0,
            red_mult_term,
            green_mult_term,
            blue_mult_term,
            alpha_mult_term,
            red_add_term,
            green_add_term,
            blue_add_term,
            alpha_add_term,
        }
    }

    /// Copy via the `(ColorTransform)` constructor
    /// (Java `new CXFORMWITHALPHA(colorTransform)`
    /// copy path used by `BUTTONRECORD` copying:
    /// terms from getters, flags recomputed with
    /// the upstream `!= 255` multiply test).
    #[must_use]
    pub fn copy_of(other: &Self) -> Self {
        let red_mult_term = other.get_red_multi();
        let green_mult_term = other.get_green_multi();
        let blue_mult_term = other.get_blue_multi();
        let alpha_mult_term = other.get_alpha_multi();
        let red_add_term = other.get_red_add();
        let green_add_term = other.get_green_add();
        let blue_add_term = other.get_blue_add();
        let alpha_add_term = other.get_alpha_add();
        Self {
            has_add_terms: red_add_term != 0
                || green_add_term != 0
                || blue_add_term != 0
                || alpha_add_term != 0,
            has_mult_terms: red_mult_term != 255
                || green_mult_term != 255
                || blue_mult_term != 255
                || alpha_mult_term != 255,
            nbits: 0,
            red_mult_term,
            green_mult_term,
            blue_mult_term,
            alpha_mult_term,
            red_add_term,
            green_add_term,
            blue_add_term,
            alpha_add_term,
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

    /// Alpha addition (Java `getAlphaAdd`).
    #[must_use]
    pub const fn get_alpha_add(&self) -> i32 {
        if self.has_add_terms {
            self.alpha_add_term
        } else {
            0
        }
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

    /// Alpha multiplier (Java `getAlphaMulti`).
    #[must_use]
    pub const fn get_alpha_multi(&self) -> i32 {
        if self.has_mult_terms {
            self.alpha_mult_term
        } else {
            256
        }
    }

    /// Applies to a packed ARGB int (Java
    /// inherited `ColorTransform.apply(int)` with
    /// this subclass's overridden getters,
    /// ColorTransform.java:64-66 via
    /// `Filtering.colorEffect`).
    #[must_use]
    pub fn apply_int(&self, color: i32) -> i32 {
        super::filters::filtering::color_effect(&ColorEffectArgs {
            rgb: color,
            red_add: self.get_red_add(),
            green_add: self.get_green_add(),
            blue_add: self.get_blue_add(),
            alpha_add: self.get_alpha_add(),
            red_mult: self.get_red_multi(),
            green_mult: self.get_green_multi(),
            blue_mult: self.get_blue_multi(),
            alpha_mult: self.get_alpha_multi(),
        })
    }

    /// Applies to gradient records (Java
    /// `ColorTransform.apply(GRADRECORD[])`
    /// ColorTransform.java:122-134: ratio/flag
    /// copied, color transformed).
    #[must_use]
    pub fn apply_grad_records(&self, records: &[GradRecord]) -> Vec<GradRecord> {
        records
            .iter()
            .map(|record| GradRecord {
                ratio: record.ratio,
                in_shape3: record.in_shape3,
                color: Rgba::from_argb_int(self.apply_int(record.color.to_int())),
            })
            .collect()
    }

    /// Merges with another transform (Java
    /// `ColorTransform.merge` ColorTransform.java:213-258:
    /// adds sum over the getters, multiplies scale
    /// as `(int)((float) a / 256 * b)`. Port
    /// materializes the combined terms (Java
    /// returns an anonymous getter-combining
    /// subclass); term-presence flags follow the
    /// getter-visible values.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "merge float multiplication (lossy by design)"
    )]
    pub fn merge_with(&self, other: &Self) -> Self {
        let combine_mult = |a: i32, b: i32| ((a as f32 / 256.0) * b as f32) as i32;
        let red_add = self.get_red_add() + other.get_red_add();
        let green_add = self.get_green_add() + other.get_green_add();
        let blue_add = self.get_blue_add() + other.get_blue_add();
        let alpha_add = self.get_alpha_add() + other.get_alpha_add();
        let red_mult = combine_mult(self.get_red_multi(), other.get_red_multi());
        let green_mult = combine_mult(self.get_green_multi(), other.get_green_multi());
        let blue_mult = combine_mult(self.get_blue_multi(), other.get_blue_multi());
        let alpha_mult = combine_mult(self.get_alpha_multi(), other.get_alpha_multi());
        Self {
            has_add_terms: red_add != 0 || green_add != 0 || blue_add != 0 || alpha_add != 0,
            has_mult_terms: red_mult != 256
                || green_mult != 256
                || blue_mult != 256
                || alpha_mult != 256,
            nbits: 0,
            red_mult_term: red_mult,
            green_mult_term: green_mult,
            blue_mult_term: blue_mult,
            alpha_mult_term: alpha_mult,
            red_add_term: red_add,
            green_add_term: green_add,
            blue_add_term: blue_add,
            alpha_add_term: alpha_add,
        }
    }

    /// Java `hashCode` over the eight getters.
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        color_transform_hash(&ColorTransformHashArgs {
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

impl Default for CxformWithAlpha {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for CxformWithAlpha {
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

impl Eq for CxformWithAlpha {}

impl fmt::Display for CxformWithAlpha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&format_color_transform(&FormatColorTransformArgs {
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
