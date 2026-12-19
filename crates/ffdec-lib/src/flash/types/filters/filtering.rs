// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.filters.Filtering`
//! (Filtering.java:613-646): the double `cut`
//! clamp and the int-packing `colorEffect`.
//! Documented deferral: the `SerializableImage`
//! raster form (Filtering.java:648-667) is AWT
//! image work deferred to FLEX-225; only the
//! pure-int form lands here (FLEX-218 tags2
//! slice 8), which every `ColorTransform.apply`
//! overload except the image one delegates to.

/// Java `cut(double)` clamp (Filtering.java:623-632):
/// round, then clamp to 0..=255.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "Java (int) Math.round cast truncates like upstream"
)]
pub fn cut(value: f64) -> i32 {
    let rounded = value.round() as i32;
    rounded.clamp(0, 255)
}

/// Port of `Filtering.colorEffect(int, ...)`
/// (Filtering.java:634-646): per-channel
/// `cut(((channel * mult) / 256) + add)` with
/// Java truncating int division, repacked ARGB.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "Java colorEffect signature carries all eight terms"
)]
pub fn color_effect(
    rgb: i32,
    red_add: i32,
    green_add: i32,
    blue_add: i32,
    alpha_add: i32,
    red_mult: i32,
    green_mult: i32,
    blue_mult: i32,
    alpha_mult: i32,
) -> i32 {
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
