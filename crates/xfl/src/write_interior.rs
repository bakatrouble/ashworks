// SPDX-License-Identifier: LGPL-3.0-or-later
//! Interior emission for `DOMShape` (fills /
//! strokes / edges), text payloads and
//! `<filters>` entries: the writer half of
//! the `interior`/`timeline`/`filters`
//! parsers, mirroring FFDec shape conversion
//! (`convertFillStyle`/`convertLineStyle1`/
//! `convertLineStyle2`/`convertShapeEdges` in
//! `XFLConverter.java:388-687`) onto the
//! shared model. Emission is genco-xml tokens
//! (see `write_tokens`).

use genco_lang_xml::Tokens;

use crate::model::{
    EdgeSegment, FillKind, GradientEntry, RawAttrs, ShapeInterior, TextData, TextRun,
};
use crate::write::{fmt_num, matrix_xml};
use crate::write_tokens::{attrs_of, container, element, empty, pair, push_opt, text};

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

fn gradient_entries_xml(entries: &[GradientEntry]) -> Vec<Tokens> {
    entries
        .iter()
        .map(|entry| {
            let attrs = merged(
                &entry.raw_attrs,
                &[
                    ("color", entry.color.clone()),
                    ("alpha", opt_num(entry.alpha)),
                    ("ratio", opt_num(entry.ratio)),
                ],
            );
            empty("GradientEntry", &attrs_of(&attrs))
        })
        .collect()
}

/// One paint element (`SolidColor` / gradients
/// / `BitmapFill`) — FFDec `convertFillStyle`
/// (`XFLConverter.java:570-687`).
pub(crate) fn paint_xml(fill: &FillKind) -> Tokens {
    match fill {
        FillKind::Solid { color, alpha } => {
            let mut attrs = Vec::new();
            push_opt(&mut attrs, "color", color.as_deref());
            if let Some(alpha) = alpha {
                attrs.push(pair("alpha", &fmt_num(*alpha)));
            }
            empty("SolidColor", &attrs)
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
        ),
        FillKind::Bitmap {
            bitmap_path,
            bitmap_is_clipped,
            matrix,
        } => {
            let mut attrs = Vec::new();
            push_opt(&mut attrs, "bitmapPath", bitmap_path.as_deref());
            if *bitmap_is_clipped {
                attrs.push(pair("bitmapIsClipped", "true"));
            }
            match matrix {
                Some(matrix) => container("BitmapFill", &attrs, &[matrix_xml(matrix)]),
                None => element("BitmapFill", &attrs, &Tokens::new()),
            }
        }
        FillKind::Unknown(name) if !name.is_empty() => empty(name, &[]),
        FillKind::Unknown(_) => {
            // Unmodeled paint with no authored name
            // (parser default for a missing paint
            // element): emit the Flash-default solid.
            empty("SolidColor", &[])
        }
    }
}

fn gradient_xml(
    tag: &str,
    spread_method: Option<&str>,
    interpolation_method: Option<&str>,
    focal_point_ratio: Option<f64>,
    matrix: Option<crate::model::Matrix2d>,
    entries: &[GradientEntry],
) -> Tokens {
    let mut attrs = Vec::new();
    push_opt(&mut attrs, "spreadMethod", spread_method);
    push_opt(&mut attrs, "interpolationMethod", interpolation_method);
    if tag == "RadialGradient" {
        let ratio = focal_point_ratio.unwrap_or(0.0);
        attrs.push(pair("focalPointRatio", &fmt_num(ratio)));
    }
    let mut parts: Vec<Tokens> = Vec::new();
    if let Some(matrix) = &matrix {
        parts.push(matrix_xml(matrix));
    }
    parts.extend(gradient_entries_xml(entries));
    container(tag, &attrs, &parts)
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
pub(crate) fn shape_interior_parts(shape: &ShapeInterior) -> Vec<Tokens> {
    let mut parts: Vec<Tokens> = Vec::new();
    if !shape.fills.is_empty() {
        let fills: Vec<Tokens> = shape
            .fills
            .iter()
            .map(|fill| {
                let attrs = merged(&fill.raw_attrs, &[("index", Some(fill.index.to_string()))]);
                container("FillStyle", &attrs_of(&attrs), &[paint_xml(&fill.fill)])
            })
            .collect();
        parts.push(container("fills", &[], &fills));
    }
    if !shape.strokes.is_empty() {
        let strokes: Vec<Tokens> = shape
            .strokes
            .iter()
            .map(|stroke| {
                let attrs = merged(
                    &stroke.raw_attrs,
                    &[("index", Some(stroke.index.to_string()))],
                );
                let stroke_attrs = merged(
                    &stroke.stroke_raw_attrs,
                    &[("weight", opt_num(stroke.weight))],
                );
                let solid = container(
                    "SolidStroke",
                    &attrs_of(&stroke_attrs),
                    &[container("fill", &[], &[paint_xml(&stroke.paint)])],
                );
                container("StrokeStyle", &attrs_of(&attrs), &[solid])
            })
            .collect();
        parts.push(container("strokes", &[], &strokes));
    }
    if !shape.edges.is_empty() {
        let edges: Vec<Tokens> = shape
            .edges
            .iter()
            .map(|edge| {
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
                empty("Edge", &attrs_of(&attrs))
            })
            .collect();
        parts.push(container("edges", &[], &edges));
    }
    parts
}

fn text_run_xml(run: &TextRun) -> Tokens {
    let attrs = text_run_attrs(run);
    container(
        "DOMTextRun",
        &[],
        &[
            // Text-only body: stays inline (the
            // characters are whitespace-significant).
            element("characters", &[], &text(&run.characters)),
            container(
                "textAttrs",
                &[],
                &[empty("DOMTextAttrs", &attrs_of(&attrs))],
            ),
        ],
    )
}

fn text_run_attrs(run: &TextRun) -> RawAttrs {
    merged(
        &run.raw_attrs,
        &[
            ("face", run.face.clone()),
            ("size", opt_num(run.size)),
            ("bitmapSize", opt_num(run.bitmap_size)),
            ("fillColor", run.fill_color.clone()),
            ("alignment", run.alignment.clone()),
            ("lineSpacing", opt_num(run.line_spacing)),
        ],
    )
}

/// Text payload `<textRuns>` for a text
/// element (FFDec `convertText`,
/// `XFLConverter.java:5549-5913`).
pub(crate) fn text_data_xml(text: &TextData) -> Tokens {
    if text.runs.is_empty() {
        return Tokens::new();
    }
    let runs: Vec<Tokens> = text.runs.iter().map(text_run_xml).collect();
    container("textRuns", &[], &runs)
}
