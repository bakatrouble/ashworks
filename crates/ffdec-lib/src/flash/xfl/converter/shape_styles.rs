// SPDX-License-Identifier: LGPL-3.0-or-later
//! Fill/line style conversion (Java
//! `convertFillStyle` / `convertLineStyle1` /
//! `convertLineStyle2`, `XFLConverter.java:570-892`).

use ash_xfl::{FillKind, FillStyleEntry, GradientEntry, RawAttrs, StrokeStyleEntry};

use crate::flash::types::fill_style::{FillGradient, FillStyle};
use crate::flash::types::line_style2::LineStyle2;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::rgba::Rgba;

use super::context::Converter;
use super::shape::{UNIT_DIVISOR, compose_matrices};
use crate::flash::types::grad_record::GradRecord;
use crate::flash::types::line_style::LineStyle;
use crate::flash::types::line_style_array::LineStyleArray;
use crate::numconv::exact_eq;

fn rgba_hex(color: &Rgba) -> String {
    format!("#{:02X}{:02X}{:02X}", color.red, color.green, color.blue)
}

fn alpha_float(color: &Rgba) -> f64 {
    f64::from(color.alpha) / 255.0
}

fn bitmap_fill_kind(converter: &mut Converter<'_>, mat: &Matrix, fill: &FillStyle) -> FillKind {
    let bitmap_id = fill.bitmap_id;
    let Some(tag) = converter.swf.get_character(bitmap_id) else {
        return FillKind::Solid {
            color: Some("#ffffff".to_string()),
            alpha: None,
        };
    };
    if !super::character::is_image(tag) {
        return FillKind::Solid {
            color: Some("#ffffff".to_string()),
            alpha: None,
        };
    }
    let path = format!(
        "{}{}",
        converter.symbol_name(bitmap_id, "Bitmap"),
        super::image_data::image_extension(tag)
    );
    let clipped = matches!(
        fill.fill_style_type,
        FillStyle::CLIPPED_BITMAP | FillStyle::NON_SMOOTHED_CLIPPED_BITMAP
    );
    let matrix = fill
        .bitmap_matrix
        .as_ref()
        .map(|bm| compose_matrices(mat, bm));
    FillKind::Bitmap {
        bitmap_path: Some(path),
        bitmap_is_clipped: clipped,
        matrix,
    }
}

/// Fill style conversion (Java
/// `convertFillStyle`, `XFLConverter.java:570-687`).
pub fn fill_style_to_kind(
    converter: &mut Converter<'_>,
    mat: &Matrix,
    fill: &FillStyle,
    shape_num: i32,
) -> FillKind {
    match fill.fill_style_type {
        FillStyle::SOLID => FillKind::Solid {
            color: fill.color.as_ref().map(rgba_hex),
            alpha: if shape_num >= 3 {
                fill.color.as_ref().map(alpha_float)
            } else {
                None
            },
        },
        FillStyle::REPEATING_BITMAP
        | FillStyle::CLIPPED_BITMAP
        | FillStyle::NON_SMOOTHED_REPEATING_BITMAP
        | FillStyle::NON_SMOOTHED_CLIPPED_BITMAP => bitmap_fill_kind(converter, mat, fill),
        FillStyle::LINEAR_GRADIENT
        | FillStyle::RADIAL_GRADIENT
        | FillStyle::FOCAL_RADIAL_GRADIENT => {
            let (spread_mode, interpolation_mode, records, focal): (
                i32,
                i32,
                Vec<GradRecord>,
                Option<f64>,
            ) = match &fill.gradient {
                Some(FillGradient::Gradient(g)) => (
                    g.spread_mode,
                    g.interpolation_mode,
                    g.gradient_records.clone(),
                    None,
                ),
                Some(FillGradient::Focal(g)) => (
                    g.spread_mode,
                    g.interpolation_mode,
                    g.gradient_records.clone(),
                    Some(f64::from(g.focal_point)),
                ),
                None => (0, 0, Vec::new(), None),
            };
            let entries: Vec<GradientEntry> = records
                .iter()
                .map(|rec| GradientEntry {
                    color: Some(rgba_hex(&rec.color)),
                    ratio: Some(f64::from(rec.ratio) / 255.0),
                    alpha: if shape_num >= 3 {
                        Some(alpha_float(&rec.color))
                    } else {
                        None
                    },
                    raw_attrs: RawAttrs::new(),
                })
                .collect();
            let interpolation_method = if interpolation_mode == 1 {
                Some("linearRGB".to_string())
            } else {
                None
            };
            let spread_method = match spread_mode {
                1 => Some("reflect".to_string()),
                2 => Some("repeat".to_string()),
                _ => None,
            };
            let matrix = fill
                .gradient_matrix
                .as_ref()
                .map(|gm| compose_matrices(mat, gm));
            if fill.fill_style_type == FillStyle::LINEAR_GRADIENT {
                FillKind::LinearGradient {
                    spread_method,
                    interpolation_method,
                    matrix,
                    entries,
                }
            } else {
                FillKind::RadialGradient {
                    spread_method,
                    interpolation_method,
                    focal_point_ratio: Some(focal.unwrap_or(0.0)),
                    matrix,
                    entries,
                }
            }
        }
        _ => FillKind::Unknown(String::new()),
    }
}

fn scale_mode(ls: &LineStyle2) -> &'static str {
    // Java getScaleMode (XFLConverter.java:487-502).
    match (ls.no_h_scale_flag, ls.no_v_scale_flag) {
        (true, true) => "none",
        (true, false) => "vertical",
        (false, true) => "horizontal",
        (false, false) => "normal",
    }
}

pub(crate) fn convert_line_style1(
    converter: &mut Converter<'_>,
    _mat: &Matrix,
    ls: &LineStyle,
    shape_num: i32,
    index: u16,
    small: bool,
) -> StrokeStyleEntry {
    let _ = converter;
    let mut weight = f64::from(ls.width) / UNIT_DIVISOR;
    if small {
        weight *= UNIT_DIVISOR;
    }
    StrokeStyleEntry {
        index,
        weight: Some(weight),
        paint: FillKind::Solid {
            color: ls.color.as_ref().map(rgba_hex),
            alpha: if shape_num >= 3 {
                ls.color.as_ref().map(alpha_float)
            } else {
                None
            },
        },
        stroke_raw_attrs: RawAttrs::from([("scaleMode".to_string(), "normal".to_string())]),
        raw_attrs: RawAttrs::new(),
    }
}

#[expect(
    clippy::float_cmp,
    reason = "exact float comparisons for miter/alpha by design"
)]
pub(crate) fn convert_line_style2(
    converter: &mut Converter<'_>,
    mat: &Matrix,
    ls: &LineStyle2,
    shape_num: i32,
    index: u16,
    small: bool,
) -> StrokeStyleEntry {
    let mut raw = RawAttrs::new();
    let mut weight = f64::from(ls.width) / UNIT_DIVISOR;
    if small {
        weight *= UNIT_DIVISOR;
    }
    if ls.pixel_hinting_flag {
        raw.insert("pixelHinting".to_string(), "true".to_string());
    }
    if ls.width == 1 {
        raw.insert("solidStyle".to_string(), "hairline".to_string());
    }
    raw.insert("scaleMode".to_string(), scale_mode(ls).to_string());
    match ls.end_cap_style {
        LineStyle2::NO_CAP => {
            raw.insert("caps".to_string(), "none".to_string());
        }
        LineStyle2::SQUARE_CAP => {
            raw.insert("caps".to_string(), "square".to_string());
        }
        _ => {}
    }
    match ls.join_style {
        LineStyle2::BEVEL_JOIN => {
            raw.insert("joints".to_string(), "bevel".to_string());
        }
        LineStyle2::MITER_JOIN => {
            raw.insert("joints".to_string(), "miter".to_string());
            if ls.miter_limit_factor != 3.0 {
                raw.insert(
                    "miterLimit".to_string(),
                    format!("{}", f64::from(ls.miter_limit_factor)),
                );
            }
        }
        _ => {}
    }
    let paint = if ls.has_fill_flag {
        ls.fill_type
            .as_ref()
            .map_or(FillKind::Unknown(String::new()), |fs| {
                fill_style_to_kind(converter, mat, fs, shape_num)
            })
    } else {
        FillKind::Solid {
            color: ls.color.as_ref().map(rgba_hex),
            alpha: ls.color.as_ref().and_then(|c| {
                let a = alpha_float(c);
                (!exact_eq(a, 1.0)).then_some(a)
            }),
        }
    };
    StrokeStyleEntry {
        index,
        weight: Some(weight),
        paint,
        stroke_raw_attrs: raw,
        raw_attrs: RawAttrs::new(),
    }
}

pub(crate) fn fill_entries(
    converter: &mut Converter<'_>,
    mat: &Matrix,
    fills: &[FillStyle],
    shape_num: i32,
) -> Vec<FillStyleEntry> {
    fills
        .iter()
        .enumerate()
        .map(|(i, fill)| FillStyleEntry {
            index: u16::try_from(i + 1).unwrap_or(u16::MAX),
            fill: fill_style_to_kind(converter, mat, fill, shape_num),
            raw_attrs: RawAttrs::new(),
        })
        .collect()
}

pub(crate) fn stroke_entries(
    converter: &mut Converter<'_>,
    mat: &Matrix,
    strokes: &LineStyleArray,
    shape_num: i32,
    small: bool,
) -> Vec<StrokeStyleEntry> {
    use crate::flash::types::line_style_array::LineStyleArray;
    match strokes {
        LineStyleArray::V1(list) if shape_num <= 3 => list
            .iter()
            .enumerate()
            .map(|(i, ls)| {
                convert_line_style1(
                    converter,
                    mat,
                    ls,
                    shape_num,
                    u16::try_from(i + 1).unwrap_or(u16::MAX),
                    small,
                )
            })
            .collect(),
        LineStyleArray::V2(list) => list
            .iter()
            .enumerate()
            .map(|(i, ls)| {
                convert_line_style2(
                    converter,
                    mat,
                    ls,
                    shape_num,
                    u16::try_from(i + 1).unwrap_or(u16::MAX),
                    small,
                )
            })
            .collect(),
        LineStyleArray::V1(list) => list
            .iter()
            .enumerate()
            .map(|(i, ls)| {
                convert_line_style1(
                    converter,
                    mat,
                    ls,
                    shape_num,
                    u16::try_from(i + 1).unwrap_or(u16::MAX),
                    small,
                )
            })
            .collect(),
    }
}
