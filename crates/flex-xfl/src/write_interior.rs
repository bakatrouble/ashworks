// SPDX-License-Identifier: LGPL-3.0-or-later
//! Interior emission for `DOMShape` (fills /
//! strokes / edges), text payloads and
//! `<filters>` entries: the writer half of
//! the `interior`/`timeline`/`filters`
//! parsers, mirroring FFDec shape conversion
//! (`convertFillStyle`/`convertLineStyle1`/
//! `convertLineStyle2`/`convertShapeEdges` in
//! `XFLConverter.java:388-687`) onto the
//! shared model.

use std::fmt::Write as _;

use crate::model::{
    EdgeSegment, FillKind, GradientEntry, RawAttrs, ShapeInterior, TextData, TextRun,
};
use crate::write::{escape_attr, escape_text, fmt_num, matrix_xml, write_attrs};

fn merged(raw: &RawAttrs, typed: &[(&str, Option<String>)]) -> RawAttrs {
    let mut out = raw.clone();
    for (name, value) in typed {
        if !out.contains_key(*name)
            && let Some(value) = value
        {
            out.insert((*name).to_string(), value.clone());
        }
    }
    out
}

fn opt_num(value: Option<f64>) -> Option<String> {
    value.map(fmt_num)
}

fn gradient_entries_xml(entries: &[GradientEntry], out: &mut String) {
    for entry in entries {
        out.push_str("<GradientEntry");
        let attrs = merged(
            &entry.raw_attrs,
            &[
                ("color", entry.color.clone()),
                ("alpha", opt_num(entry.alpha)),
                ("ratio", opt_num(entry.ratio)),
            ],
        );
        write_attrs(out, &attrs);
        out.push_str("/>");
    }
}

/// One paint element (`SolidColor` / gradients
/// / `BitmapFill`) — FFDec `convertFillStyle`
/// (`XFLConverter.java:570-687`).
pub(crate) fn paint_xml(fill: &FillKind, out: &mut String) {
    match fill {
        FillKind::Solid { color, alpha } => {
            out.push_str("<SolidColor");
            if let Some(color) = color {
                let _ = write!(out, " color=\"{}\"", escape_attr(color));
            }
            if let Some(alpha) = alpha {
                let _ = write!(out, " alpha=\"{}\"", fmt_num(*alpha));
            }
            out.push_str("/>");
        }
        FillKind::LinearGradient {
            spread_method,
            interpolation_method,
            matrix,
            entries,
        } => gradient_xml(
            "LinearGradient",
            spread_method.as_deref(),
            interpolation_method.as_deref(),
            None,
            *matrix,
            entries,
            out,
        ),
        FillKind::RadialGradient {
            spread_method,
            interpolation_method,
            focal_point_ratio,
            matrix,
            entries,
        } => gradient_xml(
            "RadialGradient",
            spread_method.as_deref(),
            interpolation_method.as_deref(),
            *focal_point_ratio,
            *matrix,
            entries,
            out,
        ),
        FillKind::Bitmap {
            bitmap_path,
            bitmap_is_clipped,
            matrix,
        } => {
            out.push_str("<BitmapFill");
            if let Some(path) = bitmap_path {
                let _ = write!(out, " bitmapPath=\"{}\"", escape_attr(path));
            }
            if *bitmap_is_clipped {
                out.push_str(" bitmapIsClipped=\"true\"");
            }
            out.push('>');
            if let Some(matrix) = matrix {
                out.push_str(&matrix_xml(matrix));
            }
            out.push_str("</BitmapFill>");
        }
        FillKind::Unknown(name) if !name.is_empty() => {
            let _ = write!(out, "<{name}/>");
        }
        FillKind::Unknown(_) => {
            // Unmodeled paint with no authored name
            // (parser default for a missing paint
            // element): emit the Flash-default solid.
            out.push_str("<SolidColor/>");
        }
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "gradient attr table mirrors the model fields"
)]
fn gradient_xml(
    tag: &str,
    spread_method: Option<&str>,
    interpolation_method: Option<&str>,
    focal_point_ratio: Option<f64>,
    matrix: Option<crate::model::Matrix2d>,
    entries: &[GradientEntry],
    out: &mut String,
) {
    let _ = write!(out, "<{tag}");
    if let Some(spread) = spread_method {
        let _ = write!(out, " spreadMethod=\"{}\"", escape_attr(spread));
    }
    if let Some(interpolation) = interpolation_method {
        let _ = write!(
            out,
            " interpolationMethod=\"{}\"",
            escape_attr(interpolation)
        );
    }
    if tag == "RadialGradient" {
        let ratio = focal_point_ratio.unwrap_or(0.0);
        let _ = write!(out, " focalPointRatio=\"{}\"", fmt_num(ratio));
    }
    out.push('>');
    if let Some(matrix) = &matrix {
        out.push_str(&matrix_xml(matrix));
    }
    gradient_entries_xml(entries, out);
    let _ = write!(out, "</{tag}>");
}

/// Encode decoded segments to the compact
/// `edges` DSL (`!` move, `|` line, `[` curve;
/// FFDec `convertShapeEdge`,
/// `XFLConverter.java:388-415`).
#[must_use]
pub(crate) fn encode_edges(segments: &[EdgeSegment]) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(segments.len());
    for segment in segments {
        parts.push(match segment {
            EdgeSegment::MoveTo(x, y) => format!("! {} {}", fmt_num(*x), fmt_num(*y)),
            EdgeSegment::LineTo(x, y) => format!("| {} {}", fmt_num(*x), fmt_num(*y)),
            EdgeSegment::CurveTo(cx, cy, x, y) => {
                format!(
                    "[ {} {} {} {}",
                    fmt_num(*cx),
                    fmt_num(*cy),
                    fmt_num(*x),
                    fmt_num(*y)
                )
            }
        });
    }
    parts.join(" ")
}

/// `DOMShape` interior: fills, strokes, edges
/// (the shape `<matrix>` is emitted by the
/// element writer from `TimelineElement.matrix`,
/// which the converter keeps equal).
pub(crate) fn shape_interior_xml(shape: &ShapeInterior, out: &mut String) {
    if !shape.fills.is_empty() {
        out.push_str("<fills>");
        for fill in &shape.fills {
            out.push_str("<FillStyle");
            let attrs = merged(&fill.raw_attrs, &[("index", Some(fill.index.to_string()))]);
            write_attrs(out, &attrs);
            out.push('>');
            paint_xml(&fill.fill, out);
            out.push_str("</FillStyle>");
        }
        out.push_str("</fills>");
    }
    if !shape.strokes.is_empty() {
        out.push_str("<strokes>");
        for stroke in &shape.strokes {
            out.push_str("<StrokeStyle");
            let attrs = merged(
                &stroke.raw_attrs,
                &[("index", Some(stroke.index.to_string()))],
            );
            write_attrs(out, &attrs);
            out.push_str("><SolidStroke");
            let stroke_attrs = merged(
                &stroke.stroke_raw_attrs,
                &[("weight", opt_num(stroke.weight))],
            );
            write_attrs(out, &stroke_attrs);
            out.push_str("><fill>");
            paint_xml(&stroke.paint, out);
            out.push_str("</fill></SolidStroke></StrokeStyle>");
        }
        out.push_str("</strokes>");
    }
    if !shape.edges.is_empty() {
        out.push_str("<edges>");
        for edge in &shape.edges {
            out.push_str("<Edge");
            let edges_value = if edge.segments.is_empty() {
                edge.edges_raw.clone()
            } else {
                Some(encode_edges(&edge.segments))
            };
            let attrs = merged(
                &edge.raw_attrs,
                &[
                    ("fillStyle0", Some(edge.fill_style_0.to_string())),
                    ("fillStyle1", Some(edge.fill_style_1.to_string())),
                    ("strokeStyle", Some(edge.stroke_style.to_string())),
                    ("edges", edges_value),
                    ("cubics", edge.cubics_raw.clone()),
                ],
            );
            write_attrs(out, &attrs);
            out.push_str("/>");
        }
        out.push_str("</edges>");
    }
}

fn text_run_xml(run: &TextRun, out: &mut String) {
    out.push_str("<DOMTextRun><characters>");
    out.push_str(&escape_text(&run.characters));
    out.push_str("</characters><textAttrs><DOMTextAttrs");
    let attrs = merged(
        &run.raw_attrs,
        &[
            ("face", run.face.clone()),
            ("size", opt_num(run.size)),
            ("bitmapSize", opt_num(run.bitmap_size)),
            ("fillColor", run.fill_color.clone()),
            ("alignment", run.alignment.clone()),
            ("lineSpacing", opt_num(run.line_spacing)),
        ],
    );
    write_attrs(out, &attrs);
    out.push_str("/></textAttrs></DOMTextRun>");
}

/// Text payload `<textRuns>` for a text
/// element (FFDec `convertText`,
/// `XFLConverter.java:5549-5913`).
pub(crate) fn text_data_xml(text: &TextData, out: &mut String) {
    if text.runs.is_empty() {
        return;
    }
    out.push_str("<textRuns>");
    for run in &text.runs {
        text_run_xml(run, out);
    }
    out.push_str("</textRuns>");
}
