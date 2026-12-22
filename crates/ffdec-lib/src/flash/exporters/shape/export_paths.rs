// SPDX-License-Identifier: LGPL-3.0-or-later
//! Fill/line dispatch driver (Java
//! `ShapeExporterBase.export` / `exportFillPath` /
//! `exportLinePath`, `ShapeExporterBase.java:164-176,330-505`):
//! walks grouped edge paths and invokes the SVG exporter
//! callbacks. Color-transform application is deferred
//! (Java applies `CXFORMWITHALPHA` per color).

use crate::flash::types::fill_style::FillStyle;
use crate::flash::types::rgba::Rgba;

use super::i_edge::IEdge;
use super::shape_export_data::ShapeExportData;
use super::svg_helpers::gradient_parts;
use super::svg_shape_exporter::{PatternImage, SvgShapeExporter};
use crate::flash::types::line_style2::LineStyle2;

/// Drive one group's fills+strokes (Java
/// `ShapeExporterBase.export`, lines 164-176, with
/// `exportFillPath`/`exportLinePath` dispatch). The
/// `image_resolver` supplies bitmap pattern sources.
pub fn export_shape_group(
    exporter: &mut SvgShapeExporter,
    data: &ShapeExportData,
    group: usize,
    image_resolver: &mut dyn FnMut(i32) -> Option<PatternImage>,
) {
    let empty: Vec<IEdge> = Vec::new();
    let fill_path = data.fill_paths.get(group).unwrap_or(&empty);
    let line_path = data.line_paths.get(group).unwrap_or(&empty);
    export_fill_path(exporter, data, fill_path, image_resolver);
    export_line_path(exporter, data, line_path, image_resolver);
    exporter.finalize_path();
}

fn export_fill_path(
    ex: &mut SvgShapeExporter,
    data: &ShapeExportData,
    path: &[IEdge],
    image_resolver: &mut dyn FnMut(i32) -> Option<PatternImage>,
) {
    let mut pos_x = i32::MAX;
    let mut pos_y = i32::MAX;
    let mut fill_style_idx = i32::MAX;
    if path.is_empty() {
        return;
    }
    for e in path {
        if fill_style_idx != e.fill_style_idx() {
            if fill_style_idx != i32::MAX {
                ex.end_fill();
            }
            fill_style_idx = e.fill_style_idx();
            pos_x = i32::MAX;
            pos_y = i32::MAX;
            let idx = usize::try_from(fill_style_idx - 1).unwrap_or(usize::MAX);
            if fill_style_idx >= 1 && idx < data.fill_styles.len() {
                let fs = &data.fill_styles[idx];
                match fs.fill_style_type {
                    FillStyle::SOLID => ex.begin_fill(fs.color),
                    FillStyle::LINEAR_GRADIENT
                    | FillStyle::RADIAL_GRADIENT
                    | FillStyle::FOCAL_RADIAL_GRADIENT => {
                        let (records, spread, interp, focal) = gradient_parts(fs);
                        ex.begin_gradient_fill(
                            fs.fill_style_type,
                            &records,
                            fs.gradient_matrix.as_ref(),
                            spread,
                            interp,
                            focal,
                        );
                    }
                    FillStyle::REPEATING_BITMAP
                    | FillStyle::CLIPPED_BITMAP
                    | FillStyle::NON_SMOOTHED_REPEATING_BITMAP
                    | FillStyle::NON_SMOOTHED_CLIPPED_BITMAP => {
                        let repeat = matches!(
                            fs.fill_style_type,
                            FillStyle::REPEATING_BITMAP | FillStyle::NON_SMOOTHED_REPEATING_BITMAP
                        );
                        let smooth = matches!(
                            fs.fill_style_type,
                            FillStyle::REPEATING_BITMAP | FillStyle::CLIPPED_BITMAP
                        );
                        ex.begin_bitmap_fill(
                            fs.bitmap_id,
                            fs.bitmap_matrix.as_ref(),
                            repeat,
                            smooth,
                            image_resolver,
                        );
                    }
                    _ => {}
                }
            } else {
                // Font shapes reference fillstyle 1 with no styles.
                ex.begin_fill(None);
            }
        }
        if pos_x != e.from_x() || pos_y != e.from_y() {
            ex.move_to(f64::from(e.from_x()), f64::from(e.from_y()));
        }
        match e {
            IEdge::Curved {
                control_x,
                control_y,
                ..
            } => ex.curve_to(
                f64::from(*control_x),
                f64::from(*control_y),
                f64::from(e.to_x()),
                f64::from(e.to_y()),
            ),
            IEdge::Straight { .. } => {
                ex.line_to(f64::from(e.to_x()), f64::from(e.to_y()));
            }
        }
        pos_x = e.to_x();
        pos_y = e.to_y();
    }
    if fill_style_idx != i32::MAX {
        ex.end_fill();
    }
}

#[expect(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "flat dispatch kept together so every case is auditable in one place"
)]
fn export_line_path(
    ex: &mut SvgShapeExporter,
    data: &ShapeExportData,
    path: &[IEdge],
    image_resolver: &mut dyn FnMut(i32) -> Option<PatternImage>,
) {
    let mut pos_x = i32::MAX;
    let mut pos_y = i32::MAX;
    let mut last_move_x = i32::MAX;
    let mut last_move_y = i32::MAX;
    let mut line_style_idx = i32::MAX;
    if path.is_empty() {
        return;
    }
    let mut auto_close = true;
    for e in path {
        if line_style_idx != e.line_style_idx() {
            line_style_idx = e.line_style_idx();
            pos_x = i32::MAX;
            pos_y = i32::MAX;
            let idx = usize::try_from(line_style_idx - 1).unwrap_or(usize::MAX);
            let ls = if line_style_idx >= 1 && idx < data.line_styles.len() {
                Some(&data.line_styles[idx])
            } else {
                None
            };
            match ls {
                Some(ls) => {
                    let mut scale_mode = "NORMAL";
                    let mut pixel_hinting = false;
                    let mut start_cap = LineStyle2::ROUND_CAP;
                    let mut end_cap = start_cap;
                    let mut join = LineStyle2::ROUND_JOIN;
                    let mut miter = 3.0f32;
                    let mut has_fill = false;
                    auto_close = true;
                    if ls.is_line_style2() {
                        if ls.no_close() {
                            auto_close = false;
                        }
                        if ls.no_h_scale_flag() && ls.no_v_scale_flag() {
                            scale_mode = "NONE";
                        } else if ls.no_h_scale_flag() {
                            scale_mode = "VERTICAL";
                        } else if ls.no_v_scale_flag() {
                            scale_mode = "HORIZONTAL";
                        }
                        pixel_hinting = ls.pixel_hinting_flag();
                        start_cap = ls.start_cap_style;
                        end_cap = ls.end_cap_style;
                        join = ls.join_style;
                        miter = ls.miter_limit_factor;
                        has_fill = ls.has_fill_flag();
                    }
                    let _ = (pixel_hinting, end_cap);
                    let mut line_color = ls.color;
                    if has_fill
                        && let Some(ft) = &ls.fill_type
                        && ft.fill_style_type == FillStyle::SOLID
                    {
                        line_color = ft.color;
                    }
                    ex.line_style(
                        f64::from(ls.width),
                        line_color,
                        scale_mode,
                        start_cap,
                        join,
                        miter,
                    );
                    if has_fill && let Some(ft) = &ls.fill_type {
                        match ft.fill_style_type {
                            FillStyle::LINEAR_GRADIENT
                            | FillStyle::RADIAL_GRADIENT
                            | FillStyle::FOCAL_RADIAL_GRADIENT => {
                                let (records, spread, interp, focal) = gradient_parts(ft);
                                ex.line_gradient_style(
                                    ft.fill_style_type,
                                    &records,
                                    ft.gradient_matrix.as_ref(),
                                    spread,
                                    interp,
                                    focal,
                                );
                            }
                            FillStyle::CLIPPED_BITMAP
                            | FillStyle::REPEATING_BITMAP
                            | FillStyle::NON_SMOOTHED_CLIPPED_BITMAP
                            | FillStyle::NON_SMOOTHED_REPEATING_BITMAP => {
                                let smooth = matches!(
                                    ft.fill_style_type,
                                    FillStyle::REPEATING_BITMAP | FillStyle::CLIPPED_BITMAP
                                );
                                ex.line_bitmap_style(
                                    ft.bitmap_id,
                                    ft.bitmap_matrix.as_ref(),
                                    smooth,
                                    image_resolver,
                                );
                            }
                            _ => {}
                        }
                    }
                }
                None => {
                    // Java: "We should never get here" black 1px style.
                    ex.line_style(
                        1.0,
                        Some(Rgba {
                            red: 0,
                            green: 0,
                            blue: 0,
                            alpha: 255,
                        }),
                        "NORMAL",
                        0,
                        0,
                        3.0,
                    );
                }
            }
        }
        if pos_x != e.from_x() || pos_y != e.from_y() {
            ex.move_to(f64::from(e.from_x()), f64::from(e.from_y()));
            last_move_x = e.from_x();
            last_move_y = e.from_y();
        }
        match e {
            IEdge::Curved {
                control_x,
                control_y,
                ..
            } => ex.curve_to(
                f64::from(*control_x),
                f64::from(*control_y),
                f64::from(e.to_x()),
                f64::from(e.to_y()),
            ),
            IEdge::Straight { .. } => {
                ex.line_to(f64::from(e.to_x()), f64::from(e.to_y()));
            }
        }
        pos_x = e.to_x();
        pos_y = e.to_y();
    }
    ex.end_lines(auto_close && last_move_x == pos_x && last_move_y == pos_y);
}
