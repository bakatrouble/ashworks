// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.filters.Filtering`
//! (Filtering.java:613-646): the double `cut`
//! clamp and the int-packing `colorEffect`.
//! Documented deferral: the `SerializableImage`
//! raster form (Filtering.java:648-667) is AWT
//! image work deferred to; only the
//! pure-int form lands here (tags2
//!), which every `ColorTransform.apply`
//! overload except the image one delegates to.

use crate::numconv::round_to_i32;

/// Java `cut(double)` clamp (Filtering.java:623-632):
/// round, then clamp to 0..=255.
#[must_use]
pub fn cut(value: f64) -> i32 {
    let rounded = round_to_i32(value);
    rounded.clamp(0, 255)
}

/// Read-only inputs of [`color_effect`].
pub struct ColorEffectInputs {
    pub rgb: i32,
    pub red_add: i32,
    pub green_add: i32,
    pub blue_add: i32,
    pub alpha_add: i32,
    pub red_mult: i32,
    pub green_mult: i32,
    pub blue_mult: i32,
}

/// Port of `Filtering.colorEffect(int, ...)`
/// (Filtering.java:634-646): per-channel
/// `cut(((channel * mult) / 256) + add)` with
/// Java truncating int division, repacked ARGB.
#[must_use]
pub fn color_effect(alpha_mult: i32, inputs: &ColorEffectInputs) -> i32 {
    let rgb = inputs.rgb;
    let red_add = inputs.red_add;
    let green_add = inputs.green_add;
    let blue_add = inputs.blue_add;
    let alpha_add = inputs.alpha_add;
    let red_mult = inputs.red_mult;
    let green_mult = inputs.green_mult;
    let blue_mult = inputs.blue_mult;

    let alpha = (rgb >> 24) & 0xff;
    let red = (rgb >> 16) & 0xff;
    let green = (rgb >> 8) & 0xff;
    let blue = rgb & 0xff;
    let red = cut(f64::from((red * red_mult) / 256 + red_add));
    let green = cut(f64::from((green * green_mult) / 256 + green_add));
    let blue = cut(f64::from((blue * blue_mult) / 256 + blue_add));
    let alpha = cut(f64::from((alpha * alpha_mult) / 256 + alpha_add));
    (alpha << 24) | (red << 16) | (green << 8) | blue
}
