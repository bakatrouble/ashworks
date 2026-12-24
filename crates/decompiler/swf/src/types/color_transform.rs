// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.ColorTransform`.
//! The int/RGB/RGBA `apply` overloads and the
//! `toRescaleOp` parameters landed
//! tags2 (`filtering::color_effect`);
//! documented deferral: the SerializableImage
//! raster `apply` (AWT).

use crate::types::filters::filtering::ColorEffectInputs;
use std::fmt;

use super::rgb::Rgb;
use crate::numconv::count_f32_i32;
use crate::types::rgba::Rgba;

/// Identity color transform base (Java
/// `ColorTransform`). The Java base getters
/// return the identity constants; subclasses
/// (`CXFORM`, `CXFORMWITHALPHA`) override them
/// per-marker. The port folds a subclass value
/// into this struct's fields (see
/// `timeline::place`), so the getters return
/// the fields: a default-constructed transform
/// is the identity (multipliers 256), and a
/// folded subclass value reads back its terms.
#[derive(Debug, Clone)]
pub struct ColorTransform {
    /// Red addition (Java `redAdd` field).
    pub red_add: i32,
    /// Green addition (Java `greenAdd` field).
    pub green_add: i32,
    /// Blue addition (Java `blueAdd` field).
    pub blue_add: i32,
    /// Alpha addition (Java `alphaAdd` field).
    pub alpha_add: i32,
    /// Red multiplier field (Java `redMulti`).
    pub red_multi: i32,
    /// Green multiplier field (Java `greenMulti`).
    pub green_multi: i32,
    /// Blue multiplier field (Java `blueMulti`).
    pub blue_multi: i32,
    /// Alpha multiplier field (Java `alphaMulti`).
    pub alpha_multi: i32,
}

impl Default for ColorTransform {
    /// Identity transform (Java base getters:
    /// adds 0, multipliers 256).
    fn default() -> Self {
        Self {
            red_add: 0,
            green_add: 0,
            blue_add: 0,
            alpha_add: 0,
            red_multi: 256,
            green_multi: 256,
            blue_multi: 256,
            alpha_multi: 256,
        }
    }
}

impl ColorTransform {
    /// Red addition (Java `getRedAdd`; base 0).
    #[must_use]
    pub const fn get_red_add(&self) -> i32 {
        self.red_add
    }

    /// Green addition (Java `getGreenAdd`; base 0).
    #[must_use]
    pub const fn get_green_add(&self) -> i32 {
        self.green_add
    }

    /// Blue addition (Java `getBlueAdd`; base 0).
    #[must_use]
    pub const fn get_blue_add(&self) -> i32 {
        self.blue_add
    }

    /// Alpha addition (Java `getAlphaAdd`; base 0).
    #[must_use]
    pub const fn get_alpha_add(&self) -> i32 {
        self.alpha_add
    }

    /// Red multiplier (Java `getRedMulti`; base 256).
    #[must_use]
    pub const fn get_red_multi(&self) -> i32 {
        self.red_multi
    }

    /// Green multiplier (Java `getGreenMulti`; base 256).
    #[must_use]
    pub const fn get_green_multi(&self) -> i32 {
        self.green_multi
    }

    /// Blue multiplier (Java `getBlueMulti`; base 256).
    #[must_use]
    pub const fn get_blue_multi(&self) -> i32 {
        self.blue_multi
    }

    /// Alpha multiplier (Java `getAlphaMulti`; base 256).
    #[must_use]
    pub const fn get_alpha_multi(&self) -> i32 {
        self.alpha_multi
    }

    /// Applies to a packed ARGB int (Java
    /// `apply(int)`, ColorTransform.java:64-66 via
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

    /// Applies to an RGB color (Java `apply(RGB)`
    /// :87-92: returns RGBA from the packed int;
    /// null ports as `None`).
    #[must_use]
    pub fn apply_rgb(&self, color: Option<&Rgb>) -> Option<Rgba> {
        color.map(|color| Rgba::from_argb_int(self.apply_int(color.to_int())))
    }

    /// Applies to an RGBA color (Java `apply(RGBA)`
    /// :100-105; null ports as `None`).
    #[must_use]
    pub fn apply_rgba(&self, color: Option<&Rgba>) -> Option<Rgba> {
        color.map(|color| Rgba::from_argb_int(self.apply_int(color.to_int())))
    }

    /// Rescale-op parameters (Java `toRescaleOp`
    /// :52-55: `RescaleOp(scales, offsets)` with
    /// scales = multi/256f per channel and offsets
    /// = adds; the port returns the pair since
    /// there is no AWT `RescaleOp` — documented
    /// adaptation).
    #[must_use]
    pub fn to_rescale_op(&self) -> ([f32; 4], [f32; 4]) {
        (
            [
                count_f32_i32(self.get_red_multi()) / 256.0,
                count_f32_i32(self.get_green_multi()) / 256.0,
                count_f32_i32(self.get_blue_multi()) / 256.0,
                count_f32_i32(self.get_alpha_multi()) / 256.0,
            ],
            [
                count_f32_i32(self.get_red_add()),
                count_f32_i32(self.get_green_add()),
                count_f32_i32(self.get_blue_add()),
                count_f32_i32(self.get_alpha_add()),
            ],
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

/// Arguments for [`color_transform_hash`].
pub struct ColorTransformHashInputs {
    pub red_add: i32,
    pub green_add: i32,
    pub blue_add: i32,
    pub alpha_add: i32,
    pub red_multi: i32,
    pub green_multi: i32,
    pub blue_multi: i32,
    pub alpha_multi: i32,
}

/// Java `ColorTransform.hashCode` chain.
#[must_use]
pub fn color_transform_hash(args: &ColorTransformHashInputs) -> i32 {
    let ColorTransformHashInputs {
        red_add,
        green_add,
        blue_add,
        alpha_add,
        red_multi,
        green_multi,
        blue_multi,
        alpha_multi,
    } = *args;
    let mut hash: i32 = 3;
    hash = 97_i32.wrapping_mul(hash).wrapping_add(red_add);
    hash = 97_i32.wrapping_mul(hash).wrapping_add(green_add);
    hash = 97_i32.wrapping_mul(hash).wrapping_add(blue_add);
    hash = 97_i32.wrapping_mul(hash).wrapping_add(alpha_add);
    hash = 97_i32.wrapping_mul(hash).wrapping_add(red_multi);
    hash = 97_i32.wrapping_mul(hash).wrapping_add(green_multi);
    hash = 97_i32.wrapping_mul(hash).wrapping_add(blue_multi);
    hash = 97_i32.wrapping_mul(hash).wrapping_add(alpha_multi);
    hash
}

/// Arguments for [`format_color_transform`].
pub struct FormatColorTransformInputs {
    pub red_add: i32,
    pub green_add: i32,
    pub blue_add: i32,
    pub alpha_add: i32,
    pub red_multi: i32,
    pub green_multi: i32,
    pub blue_multi: i32,
    pub alpha_multi: i32,
}

/// Java `ColorTransform.toString` format over the
/// effective getter values.
#[must_use]
pub fn format_color_transform(args: &FormatColorTransformInputs) -> String {
    let FormatColorTransformInputs {
        red_add,
        green_add,
        blue_add,
        alpha_add,
        red_multi,
        green_multi,
        blue_multi,
        alpha_multi,
    } = *args;
    format!(
        "[colorTransform redAdd={red_add}, greenAdd={green_add}, blueAdd={blue_add}, alphaAdd={alpha_add}, redMulti={red_multi}, greenMulti={green_multi}, blueMulti={blue_multi}, alphaMulti={alpha_multi}]"
    )
}

impl PartialEq for ColorTransform {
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

impl Eq for ColorTransform {}

impl fmt::Display for ColorTransform {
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
