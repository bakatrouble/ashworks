// SPDX-License-Identifier: LGPL-3.0-or-later
//! Filter conversion (Java `convertFilter`,
//! `XFLConverter.java:1555-1691`, and
//! `convertAdjustColorFilter` :6925-6933 via
//! `ColorMatrixConvertor.convertFromMatrix`,
//! `types/filters/ColorMatrixConvertor.java`).

use flex_xfl::{
    AdjustColorData, BevelData, BlurData, DropShadowData, FilterEntry, FilterKind, GlowData,
    GradientEntryData, GradientFilterData, RawAttrs,
};

use crate::flash::types::filters::filter::Filter;
use crate::flash::types::rgba::Rgba;

fn hex(color: &Rgba) -> String {
    format!("#{:02X}{:02X}{:02X}", color.red, color.green, color.blue)
}

fn alpha_if_translucent(color: &Rgba) -> Option<f64> {
    (color.alpha != 255).then(|| f64::from(color.alpha) / 255.0)
}

fn rad_to_deg(rad: f64) -> f64 {
    rad * 180.0 / core::f64::consts::PI
}

fn bevel_type(on_top: bool, inner_shadow: bool) -> Option<String> {
    if on_top && !inner_shadow {
        Some("full".to_string())
    } else if !inner_shadow {
        Some("outer".to_string())
    } else {
        None
    }
}

fn gradient_entries(colors: &[Rgba], ratios: &[i32]) -> Vec<GradientEntryData> {
    colors
        .iter()
        .enumerate()
        .map(|(i, color)| GradientEntryData {
            color: Some(hex(color)),
            alpha: alpha_if_translucent(color),
            ratio: ratios.get(i).map(|r| f64::from(*r) / 255.0),
        })
        .collect()
}

fn entry(kind: FilterKind) -> FilterEntry {
    FilterEntry {
        kind,
        raw_attrs: RawAttrs::new(),
    }
}

/// Convert one SWF filter (Java
/// `convertFilter`; convolution filters have
/// no Java arm and are dropped, as upstream).
#[must_use]
pub fn convert_filter(filter: &Filter) -> Option<FilterEntry> {
    match filter {
        Filter::DropShadow(f) => Some(entry(FilterKind::DropShadow(DropShadowData {
            blur_x: Some(f.blur_x),
            blur_y: Some(f.blur_y),
            angle: Some(rad_to_deg(f.angle)),
            distance: Some(f.distance),
            strength: Some(f64::from(f.strength)),
            quality: Some(f64::from(f.passes)),
            knockout: f.knockout,
            inner: f.inner_shadow,
            hide_object: !f.composite_source,
            color: Some(hex(&f.drop_shadow_color)),
            alpha: alpha_if_translucent(&f.drop_shadow_color),
        }))),
        Filter::Blur(f) => Some(entry(FilterKind::Blur(BlurData {
            blur_x: Some(f.blur_x),
            blur_y: Some(f.blur_y),
            quality: Some(f64::from(f.passes)),
        }))),
        Filter::Glow(f) => Some(entry(FilterKind::Glow(GlowData {
            blur_x: Some(f.blur_x),
            blur_y: Some(f.blur_y),
            strength: Some(f64::from(f.strength)),
            quality: Some(f64::from(f.passes)),
            inner: f.inner_glow,
            knockout: f.knockout,
            color: Some(hex(&f.glow_color)),
            alpha: alpha_if_translucent(&f.glow_color),
        }))),
        Filter::Bevel(f) => Some(entry(FilterKind::Bevel(BevelData {
            blur_x: Some(f.blur_x),
            blur_y: Some(f.blur_y),
            angle: Some(rad_to_deg(f.angle)),
            distance: Some(f.distance),
            strength: Some(f64::from(f.strength)),
            quality: Some(f64::from(f.passes)),
            knockout: f.knockout,
            bevel_type: bevel_type(f.on_top, f.inner_shadow),
            highlight_color: Some(hex(&f.highlight_color)),
            highlight_alpha: alpha_if_translucent(&f.highlight_color),
            shadow_color: Some(hex(&f.shadow_color)),
            shadow_alpha: alpha_if_translucent(&f.shadow_color),
        }))),
        Filter::GradientGlow(f) => Some(entry(FilterKind::GradientGlow(GradientFilterData {
            blur_x: Some(f.blur_x),
            blur_y: Some(f.blur_y),
            angle: Some(rad_to_deg(f.angle)),
            distance: Some(f.distance),
            strength: Some(f64::from(f.strength)),
            quality: Some(f64::from(f.passes)),
            knockout: f.knockout,
            bevel_type: bevel_type(f.on_top, f.inner_shadow),
            entries: gradient_entries(&f.gradient_colors, &f.gradient_ratio),
        }))),
        Filter::GradientBevel(f) => Some(entry(FilterKind::GradientBevel(GradientFilterData {
            blur_x: Some(f.blur_x),
            blur_y: Some(f.blur_y),
            angle: Some(rad_to_deg(f.angle)),
            distance: Some(f.distance),
            strength: Some(f64::from(f.strength)),
            quality: Some(f64::from(f.passes)),
            knockout: f.knockout,
            bevel_type: bevel_type(f.on_top, f.inner_shadow),
            entries: gradient_entries(&f.gradient_colors, &f.gradient_ratio),
        }))),
        Filter::ColorMatrix(f) => {
            let (brightness, contrast, saturation, hue) = convert_from_matrix(&f.matrix);
            Some(entry(FilterKind::AdjustColor(AdjustColorData {
                brightness: Some(f64::from(brightness)),
                contrast: Some(f64::from(contrast)),
                saturation: Some(f64::from(saturation)),
                hue: Some(f64::from(hue)),
            })))
        }
        Filter::Convolution(_) => None,
    }
}

/// Convert a list of SWF filters.
#[must_use]
pub fn convert_filters(filters: &[Option<Filter>]) -> Vec<FilterEntry> {
    filters
        .iter()
        .filter_map(|f| f.as_ref().and_then(convert_filter))
        .collect()
}

/// Contrast table (Java `contrastMap`,
/// `ColorMatrixConvertor.java:27-38`).
const CONTRAST_MAP: [f64; 101] = [
    0.0, 0.01, 0.02, 0.04, 0.05, 0.06, 0.07, 0.08, 0.1, 0.11, 0.12, 0.14, 0.15, 0.16, 0.17, 0.18,
    0.20, 0.21, 0.22, 0.24, 0.25, 0.27, 0.28, 0.30, 0.32, 0.34, 0.36, 0.38, 0.40, 0.42, 0.44, 0.46,
    0.48, 0.5, 0.53, 0.56, 0.59, 0.62, 0.65, 0.68, 0.71, 0.74, 0.77, 0.80, 0.83, 0.86, 0.89, 0.92,
    0.95, 0.98, 1.0, 1.06, 1.12, 1.18, 1.24, 1.30, 1.36, 1.42, 1.48, 1.54, 1.60, 1.66, 1.72, 1.78,
    1.84, 1.90, 1.96, 2.0, 2.12, 2.25, 2.37, 2.50, 2.62, 2.75, 2.87, 3.0, 3.2, 3.4, 3.6, 3.8, 4.0,
    4.3, 4.7, 4.9, 5.0, 5.5, 6.0, 6.5, 6.8, 7.0, 7.3, 7.5, 7.8, 8.0, 8.4, 8.7, 9.0, 9.4, 9.6, 9.8,
    10.0,
];

#[allow(
    clippy::cast_possible_truncation,
    clippy::float_cmp,
    reason = "Java Math.round casts and exact sentinel comparisons"
)]
fn norm_hue(h: f64) -> i32 {
    let h = if h.is_nan() {
        -core::f64::consts::PI
    } else {
        h
    };
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java (int) Math.round cast"
    )]
    let mut ret = (h * 180.0 / core::f64::consts::PI).round() as i32;
    while ret > 180 {
        ret -= 360;
    }
    while ret < -180 {
        ret += 360;
    }
    ret
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::float_cmp,
    reason = "Java Math.round casts and exact sentinel comparisons"
)]
fn norm_brightness(b: f64) -> i32 {
    if b.is_nan() { -100 } else { b.round() as i32 }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::float_cmp,
    reason = "Java Math.round casts and exact sentinel comparisons"
)]
fn norm_saturation(s: f64) -> i32 {
    if s.is_nan() {
        -100
    } else if s == 1.0 {
        0
    } else if s - 1.0 < 0.0 {
        ((s - 1.0) * 100.0).round() as i32
    } else {
        (((s - 1.0) * 100.0) / 3.0).round() as i32
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::float_cmp,
    reason = "Java Math.round casts and exact sentinel comparisons"
)]
fn norm_contrast(c: f64) -> i32 {
    if c == 127.0 {
        0
    } else if c - 127.0 < 0.0 {
        ((c - 127.0) * 100.0 / 127.0).round() as i32
    } else {
        let c = (c - 127.0) / 127.0;
        let c = (c * 100.0).round() / 100.0;
        for (i, value) in CONTRAST_MAP.iter().enumerate() {
            if *value >= c {
                return i32::try_from(i).unwrap_or(100);
            }
        }
        100
    }
}

#[allow(
    clippy::float_cmp,
    reason = "Java sameDouble uses == before epsilon (ColorMatrixConvertor)"
)]
fn same_double(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() < 0.00001
}

/// Reverse color-matrix conversion (Java
/// `ColorMatrixConvertor.convertFromMatrix`):
/// returns (brightness, contrast, saturation,
/// hue).
#[must_use]
pub fn convert_from_matrix(matrix: &[f32]) -> (i32, i32, i32, i32) {
    let at = |index: usize| -> f64 { matrix.get(index).map_or(0.0, |v| f64::from(*v)) };
    // Java fills matrix2d[j][i] transposed from
    // the row-major 4x5 input.
    let m2d = |j: usize, i: usize| at(i * 5 + j);
    let a11 = m2d(0, 0);
    let a12 = m2d(0, 1);
    let a13 = m2d(0, 2);
    let a21 = m2d(1, 0);
    let a22 = m2d(1, 1);
    let a23 = m2d(1, 2);
    let a31 = m2d(2, 0);
    let a32 = m2d(2, 1);
    let a33 = m2d(2, 2);
    let a41 = m2d(4, 0);
    let sqrt_term = (216_225.0 * a11 * a11 + 332_369.0 * a12 * a12 - 397_828.0 * a12 * a13
        + 281_684.0 * a13 * a13
        - 930.0 * a11 * (287.0 * a12 + 178.0 * a13))
        .sqrt();
    let b = (24_872_168_661_075.0 * a11 * a11 - 151_430_415_740_925.0 * a12
        + 341_095_051_289_483.0 * a12 * a12
        - 15_302_094_789_450.0 * a13
        + 82_428_663_495_404.0 * a12 * a13
        - 4_592_294_873_812.0 * a13 * a13
        + 43_556_251_470.0 * sqrt_term
        + 2_384_730_956_550.0 * a12 * a41
        + 240_977_870_700.0 * a13 * a41
        - 685_925_220.0 * sqrt_term * a41
        + 465.0
            * a11
            * (466_201_717_582.0 * a12
                + 55_756_962_908.0 * a13
                + 764_132_175.0 * (-127.0 + 2.0 * a41)))
        / (391_687_695_450.0 * a11 * a11
            + 5_371_575_610_858.0 * a12 * a12
            + 1_298_089_188_904.0 * a12 * a13
            - 72_319_604_312.0 * a13 * a13
            + 1860.0 * a11 * (1_835_439_833.0 * a12 + 219_515_602.0 * a13));
    let c = (127.0 * (495_225.0 * a11 + 1_661_845.0 * a12 + 167_930.0 * a13 + 478.0 * sqrt_term))
        / 717_495.0;
    let mut h = 2.0
        * (((-465.0 * a11 + 287.0 * a12 + 178.0 * a13 + sqrt_term) / (500.0 * (a12 - a13))).atan()
            + core::f64::consts::PI);
    let s = (1543.0
        * (-103_355_550.0 * a11 * a11 - 158_872_382.0 * a12 * a12 + 190_161_784.0 * a12 * a13
            - 134_644_952.0 * a13 * a13
            + 1_661_845.0 * a12 * sqrt_term
            + 167_930.0 * a13 * sqrt_term
            + 465.0 * a11 * (274_372.0 * a12 + 170_168.0 * a13 + 1065.0 * sqrt_term)))
        / (195_843_847_725.0 * a11 * a11
            + 2_685_787_805_429.0 * a12 * a12
            + 649_044_594_452.0 * a12 * a13
            - 36_159_802_156.0 * a13 * a13
            + 930.0 * a11 * (1_835_439_833.0 * a12 + 219_515_602.0 * a13));
    if same_double(a12, 1543.0 * a31 / 410.0)
        && same_double(a12, 1543.0 * a32 / 410.0)
        && same_double(a21, 3047.0 * a12 / 1543.0)
        && same_double(a23, 3047.0 * a12 / 1543.0)
        && same_double(a22, a11 + (1504.0 * a12) / 1543.0)
        && same_double((1133.0 * a12) / 1543.0 + a33, a11)
        && !same_double(a11, a12)
        && !same_double(a11 + 3457.0 * a12 / 1543.0, 0.0)
    {
        h = 0.0;
    }
    (
        norm_brightness(b),
        norm_contrast(c),
        norm_saturation(s),
        norm_hue(h),
    )
}
