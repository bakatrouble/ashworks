// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared SVG helpers for the shape exporters: number
//! formatting (Java `Double.toString` / `roundPixels20` /
//! `roundPixels400`), matrix transformation strings
//! (`commonshape/Matrix.java:297-306,438-440`), base64, and
//! gradient element population
//! (`SVGShapeExporter.populateGradientElement`).

use crate::flash::types::fill_style::FillStyle;
use crate::flash::types::grad_record::GradRecord;
use crate::flash::types::matrix::Matrix;

/// Even-odd winding (Java `ShapeTag.WIND_EVEN_ODD`).
pub const WIND_EVEN_ODD: i32 = 0;
/// Non-zero winding (Java `ShapeTag.WIND_NONZERO`).
pub const WIND_NONZERO: i32 = 1;

/// SWF twips per pixel (Java `SWF.unitDivisor`).
pub const UNIT_DIVISOR: f64 = 20.0;

pub(crate) fn round_pixels20(pixels: f64) -> f64 {
    (pixels * 100.0).round() / 100.0
}

pub(crate) fn round_pixels400(pixels: f64) -> f64 {
    (pixels * 10000.0).round() / 10000.0
}

/// Java `Double.toString` approximation (integral values
/// print `1.0`).
pub(crate) fn java_double(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1.0e15 {
        format!("{v:.1}")
    } else {
        format!("{v}")
    }
}

pub(crate) fn java_f32(v: f32) -> String {
    java_double(f64::from(v))
}

pub(crate) fn pushf(out: &mut String, args: core::fmt::Arguments<'_>) {
    use core::fmt::Write as _;
    let _ = out.write_fmt(args);
}

/// SVG transformation string (Java
/// `Matrix.getSvgTransformationString`,
/// `commonshape/Matrix.java:297-306`).
#[must_use]
pub fn svg_transformation_string(m: &Matrix, translate_divisor: f64, unit_divisor: f64) -> String {
    let tx = round_pixels400(f64::from(m.translate_x) / translate_divisor);
    let ty = round_pixels400(f64::from(m.translate_y) / translate_divisor);
    let r0 = round_pixels400(f64::from(m.rotate_skew0) / unit_divisor);
    let r1 = round_pixels400(f64::from(m.rotate_skew1) / unit_divisor);
    let sx = round_pixels400(f64::from(m.scale_x) / unit_divisor);
    let sy = round_pixels400(f64::from(m.scale_y) / unit_divisor);
    format!(
        "matrix({} {} {} {} {} {})",
        java_double(sx),
        java_double(r0),
        java_double(r1),
        java_double(sy),
        java_double(tx),
        java_double(ty)
    )
}

/// Standard base64 (Java `Helper.byteArrayToBase64String`).
#[must_use]
pub fn base64_encode(data: &[u8]) -> String {
    const ALPHA: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(ALPHA[(n >> 18) as usize & 63] as char);
        out.push(ALPHA[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHA[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHA[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Gradient element (Java `populateGradientElement`).
#[must_use]
pub fn populate_gradient(
    zoom: f64,
    type_: i32,
    records: &[GradRecord],
    matrix: Option<&Matrix>,
    spread_method: i32,
    interpolation_method: i32,
    focal_ratio: f32,
) -> String {
    use ash_print::xml::{XmlPrintOptions, element, empty_element, print_node_with_options};
    let options = XmlPrintOptions::standalone();
    let elem = if type_ == FillStyle::LINEAR_GRADIENT {
        "linearGradient"
    } else {
        "radialGradient"
    };
    let mut attrs: Vec<(String, String)> =
        vec![("gradientUnits".to_string(), "userSpaceOnUse".to_string())];
    if type_ == FillStyle::LINEAR_GRADIENT {
        attrs.push(("x1".to_string(), "-819.2".to_string()));
        attrs.push(("x2".to_string(), "819.2".to_string()));
    } else {
        attrs.push(("r".to_string(), "819.2".to_string()));
        attrs.push(("cx".to_string(), "0".to_string()));
        attrs.push(("cy".to_string(), "0".to_string()));
        if focal_ratio != 0.0 {
            attrs.push((
                "fx".to_string(),
                java_double(819.2 * f64::from(focal_ratio)),
            ));
            attrs.push(("fy".to_string(), "0".to_string()));
        }
    }
    let spread = match spread_method {
        crate::flash::types::gradient::Gradient::SPREAD_REFLECT_MODE => Some("reflect"),
        crate::flash::types::gradient::Gradient::SPREAD_REPEAT_MODE => Some("repeat"),
        crate::flash::types::gradient::Gradient::SPREAD_PAD_MODE => Some("pad"),
        _ => None,
    };
    if let Some(s) = spread {
        attrs.push(("spreadMethod".to_string(), s.to_string()));
    }
    if interpolation_method
        == crate::flash::types::gradient::Gradient::INTERPOLATION_LINEAR_RGB_MODE
    {
        attrs.push(("color-interpolation".to_string(), "linearRGB".to_string()));
    }
    if let Some(m) = matrix {
        let t = svg_transformation_string(m, UNIT_DIVISOR / zoom, 1.0);
        attrs.push(("gradientTransform".to_string(), t));
    }
    let attr_refs: Vec<(&str, &str)> = attrs
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let mut stops = Vec::new();
    for rec in records {
        let rgb = crate::flash::types::rgb::Rgb {
            red: rec.color.red,
            green: rec.color.green,
            blue: rec.color.blue,
        };
        let offset = java_double(f64::from(rec.ratio) / 255.0);
        let mut stop_attrs: Vec<(String, String)> = vec![
            ("offset".to_string(), offset),
            ("stop-color".to_string(), rgb.to_hex_rgb()),
        ];
        if rec.color.alpha != 255 {
            stop_attrs.push((
                "stop-opacity".to_string(),
                java_f32(rec.color.get_alpha_float()),
            ));
        }
        let stop_refs: Vec<(&str, &str)> = stop_attrs
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        stops.push(empty_element("stop", &stop_refs, &options));
    }
    let node = element(elem, &attr_refs, stops, &options);
    print_node_with_options(&node, &|_: &String| ash_doc_ir::Doc::empty(), &options).render(
        &ash_doc_ir::RenderOptions {
            max_width: usize::MAX,
            ..ash_doc_ir::RenderOptions::default()
        },
    )
}

/// Gradient payload parts (Java `fillStyle.gradient` +
/// focal point extraction in `ShapeExporterBase`).
#[must_use]
pub fn gradient_parts(fs: &FillStyle) -> (Vec<GradRecord>, i32, i32, f32) {
    match &fs.gradient {
        Some(crate::flash::types::fill_style::FillGradient::Gradient(g)) => (
            g.gradient_records.clone(),
            g.spread_mode,
            g.interpolation_mode,
            0.0,
        ),
        Some(crate::flash::types::fill_style::FillGradient::Focal(g)) => (
            g.gradient_records.clone(),
            g.spread_mode,
            g.interpolation_mode,
            g.focal_point,
        ),
        None => (Vec::new(), 0, 0, 0.0),
    }
}
