// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.xfl.shapefixer.ShapeFixer`
//! (layer split/combine + fix pipeline; sweep
//! overlap detection in `shape_fixer_sweep`,
//! the old O(n^2) detector in `shape_fixer_legacy`).
//!
//! Deviations: `Configuration.flaExportFixShapes`
//! (shipped default `true`, `Configuration.java`
//! `@ConfigurationDefaultBoolean(true)`) is a
//! parameter instead of a global read; Java
//! `main` demo and `System.err` debug prints
//! dropped; `combineLayers` null advanced
//! records (non-2/3-point edges, unreachable
//! for real edges) are skipped instead of
//! inserting nulls.

use crate::flash::math::bezier_edge::BezierEdge;
use crate::flash::math::point2d::Point2d;
use crate::flash::types::fill_style_array::FillStyleArray;
use crate::flash::types::line_style_array::LineStyleArray;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;
use crate::flash::xfl::shapefixer::switched_fill_sides_fixer_fix::FixSwitchedFillsInputs;

use super::curved_edge_record_advanced::CurvedEdgeRecordAdvanced;
use super::shape_record_advanced::ShapeRecordAdvanced;
use super::straight_edge_record_advanced::StraightEdgeRecordAdvanced;
use super::style_change_record_advanced::StyleChangeRecordAdvanced;
use super::switched_fill_sides_fixer_fix::fix_switched_fills;

/// Read-only inputs of [`ShapeFixerHook::before_handle`]
/// and the inherent `MorphShapeFixer::before_handle`.
pub struct BeforeHandleInputs<'a> {
    pub shape_num: i32,
    pub base_fill_styles: &'a FillStyleArray,
    pub base_line_styles: &'a LineStyleArray,
}

/// Mutable outputs of [`ShapeFixerHook::before_handle`]
/// and the inherent `MorphShapeFixer::before_handle`.
pub struct BeforeHandleOutputs<'a> {
    pub shapes: &'a mut Vec<Vec<BezierEdge>>,
    pub fill_styles0: &'a mut Vec<i32>,
    pub fill_styles1: &'a mut Vec<i32>,
    pub line_styles: &'a mut Vec<i32>,
    pub layers: &'a mut Vec<i32>,
    pub fill_style_layers: &'a mut Vec<Option<FillStyleArray>>,
    pub line_style_layers: &'a mut Vec<Option<LineStyleArray>>,
}

/// Pre-processing hook (Java `beforeHandle`
/// override point; no-op by default).
pub trait ShapeFixerHook {
    /// Hook body (Java `beforeHandle`).
    fn before_handle(&self, inputs: &BeforeHandleInputs<'_>, outputs: &mut BeforeHandleOutputs<'_>);
}

/// No-op hook (Java base `ShapeFixer.beforeHandle`).
#[derive(Debug, Clone, Copy, Default)]
pub struct NoHook;

impl ShapeFixerHook for NoHook {
    fn before_handle(
        &self,
        _inputs: &BeforeHandleInputs<'_>,
        _outputs: &mut BeforeHandleOutputs<'_>,
    ) {
    }
}

/// Shape fixer (Java `ShapeFixer`).
#[derive(Debug, Clone, Copy, Default)]
pub struct ShapeFixer {
    /// Debug print flag (Java `DEBUG_PRINT`,
    /// always false upstream; retained, unused).
    pub debug_print: bool,
}

struct LayeredShapes {
    shapes: Vec<Vec<BezierEdge>>,
    fill_styles0: Vec<i32>,
    fill_styles1: Vec<i32>,
    line_styles: Vec<i32>,
    layers: Vec<i32>,
    fill_style_layers: Vec<Option<FillStyleArray>>,
    line_style_layers: Vec<Option<LineStyleArray>>,
}

fn split_to_layers(records: &[ShapeRecord]) -> LayeredShapes {
    let mut shapes: Vec<Vec<BezierEdge>> = Vec::new();
    let mut fill_styles0: Vec<i32> = Vec::new();
    let mut fill_styles1: Vec<i32> = Vec::new();
    let mut line_styles: Vec<i32> = Vec::new();
    let mut layers: Vec<i32> = Vec::new();
    let mut fill_style_layers: Vec<Option<FillStyleArray>> = Vec::new();
    let mut line_style_layers: Vec<Option<LineStyleArray>> = Vec::new();
    let mut current_shape: Vec<BezierEdge> = Vec::new();
    let (mut fill0, mut fill1, mut line_style) = (0_i32, 0_i32, 0_i32);
    let mut layer: i32 = -1;
    let (mut x, mut y) = (0_i32, 0_i32);
    for rec in records {
        if let ShapeRecord::StyleChange(scr) = rec {
            if (scr.state_move_to
                || scr.state_new_styles
                || scr.state_fill_style0
                || scr.state_fill_style1
                || scr.state_line_style)
                && !current_shape.is_empty()
            {
                {
                    shapes.push(std::mem::take(&mut current_shape));
                    fill_styles0.push(fill0);
                    fill_styles1.push(fill1);
                    line_styles.push(line_style);
                    layers.push(layer);
                }
            }
            if scr.state_new_styles {
                layer += 1;
                fill0 = 0;
                fill1 = 0;
                line_style = 0;
                fill_style_layers.push(scr.fill_styles.clone());
                line_style_layers.push(scr.line_styles.clone());
            }
            if scr.state_fill_style0 {
                fill0 = scr.fill_style0;
            }
            if scr.state_fill_style1 {
                fill1 = scr.fill_style1;
            }
            if scr.state_line_style {
                line_style = scr.line_style;
            }
        }
        match rec {
            ShapeRecord::Straight(_) => {
                let x2 = rec.change_x(x);
                let y2 = rec.change_y(y);
                current_shape.push(BezierEdge::line(
                    f64::from(x),
                    f64::from(y),
                    f64::from(x2),
                    f64::from(y2),
                ));
            }
            ShapeRecord::Curved(cer) => {
                let cx = x + cer.control_delta_x;
                let cy = y + cer.control_delta_y;
                let ax = cx + cer.anchor_delta_x;
                let ay = cy + cer.anchor_delta_y;
                current_shape.push(BezierEdge::quad(
                    f64::from(x),
                    f64::from(y),
                    f64::from(cx),
                    f64::from(cy),
                    f64::from(ax),
                    f64::from(ay),
                ));
            }
            ShapeRecord::End(_) => {
                if !current_shape.is_empty() {
                    shapes.push(std::mem::take(&mut current_shape));
                    fill_styles0.push(fill0);
                    fill_styles1.push(fill1);
                    line_styles.push(line_style);
                    layers.push(layer);
                }
            }
            ShapeRecord::StyleChange(_) => {}
        }
        x = rec.change_x(x);
        y = rec.change_y(y);
    }
    LayeredShapes {
        shapes,
        fill_styles0,
        fill_styles1,
        line_styles,
        layers,
        fill_style_layers,
        line_style_layers,
    }
}

fn bezier_to_advanced_record(be: &BezierEdge) -> Option<ShapeRecordAdvanced> {
    if be.points.len() == 2 {
        Some(ShapeRecordAdvanced::Straight(StraightEdgeRecordAdvanced {
            delta_x: be.points[1].x - be.points[0].x,
            delta_y: be.points[1].y - be.points[0].y,
        }))
    } else if be.points.len() == 3 {
        Some(ShapeRecordAdvanced::Curved(CurvedEdgeRecordAdvanced {
            control_delta_x: be.points[1].x - be.points[0].x,
            control_delta_y: be.points[1].y - be.points[0].y,
            anchor_delta_x: be.points[2].x - be.points[1].x,
            anchor_delta_y: be.points[2].y - be.points[1].y,
        }))
    } else {
        None
    }
}

fn combine_layers(layered: &LayeredShapes) -> Vec<ShapeRecordAdvanced> {
    let mut ret: Vec<ShapeRecordAdvanced> = Vec::new();
    let mut layer: i32 = -1;
    let (mut dx, mut dy): (f64, f64);
    for (i, bes) in layered.shapes.iter().enumerate() {
        if bes.is_empty() {
            continue;
        }
        dx = bes[0].points[0].x;
        dy = bes[0].points[0].y;
        let mut scr = StyleChangeRecordAdvanced {
            state_move_to: true,
            move_delta_x: dx,
            move_delta_y: dy,
            ..StyleChangeRecordAdvanced::default()
        };
        let new_layer = layered.layers[i];
        if new_layer != layer {
            scr.state_new_styles = true;
            scr.fill_styles = layered
                .fill_style_layers
                .get(usize::try_from(new_layer).unwrap_or(usize::MAX))
                .cloned()
                .flatten();
            scr.line_styles = layered
                .line_style_layers
                .get(usize::try_from(new_layer).unwrap_or(usize::MAX))
                .cloned()
                .flatten();
        }
        layer = new_layer;
        scr.state_fill_style0 = true;
        scr.fill_style0 = layered.fill_styles0[i];
        scr.state_fill_style1 = true;
        scr.fill_style1 = layered.fill_styles1[i];
        scr.state_line_style = true;
        scr.line_style = layered.line_styles[i];
        ret.push(ShapeRecordAdvanced::StyleChange(scr));
        for be in bes {
            let begin = *be.get_begin_point();
            if begin != Point2d::new(dx, dy) {
                let sm = StyleChangeRecordAdvanced {
                    state_move_to: true,
                    move_delta_x: begin.x,
                    move_delta_y: begin.y,
                    ..StyleChangeRecordAdvanced::default()
                };
                ret.push(ShapeRecordAdvanced::StyleChange(sm));
            }
            dx = be.get_end_point().x;
            dy = be.get_end_point().y;
            if let Some(sra) = bezier_to_advanced_record(be) {
                ret.push(sra);
            }
        }
    }
    ret
}

/// Arguments for [`fix_with_options`].
pub struct FixWithOptionsInputs<'a> {
    pub records: &'a [ShapeRecord],
    pub shape_num: i32,
    pub base_fill_styles: &'a FillStyleArray,
    pub base_line_styles: &'a LineStyleArray,
    pub was_small: bool,
    pub tiny_fill_loop_span: f64,
    pub fix_shapes: bool,
    pub hook: &'a dyn ShapeFixerHook,
}

impl ShapeFixer {
    /// Fixes with default options (Java
    /// `fix(records, shapeNum, base, base, wasSmall)`:
    /// `Configuration.flaExportFixShapes` reads
    /// its shipped default `true`).
    #[must_use]
    pub fn fix(
        &self,
        records: &[ShapeRecord],
        shape_num: i32,
        base_fill_styles: &FillStyleArray,
        base_line_styles: &LineStyleArray,
        was_small: bool,
    ) -> Vec<ShapeRecordAdvanced> {
        self.fix_with_options(&FixWithOptionsInputs {
            records,
            shape_num,
            base_fill_styles,
            base_line_styles,
            was_small,
            tiny_fill_loop_span: 0.0,
            fix_shapes: true,
            hook: &NoHook,
        })
    }

    /// Full fix pipeline (Java
    /// `fix(records, shapeNum, base, base,
    /// wasSmall, tinyFillLoopSpan)`).
    #[must_use]
    pub fn fix_with_options(&self, args: &FixWithOptionsInputs) -> Vec<ShapeRecordAdvanced> {
        let FixWithOptionsInputs {
            records,
            shape_num,
            base_fill_styles,
            base_line_styles,
            was_small,
            tiny_fill_loop_span,
            fix_shapes,
            hook,
        } = *args;
        let mut layered = split_to_layers(records);
        hook.before_handle(
            &BeforeHandleInputs {
                shape_num,
                base_fill_styles,
                base_line_styles,
            },
            &mut BeforeHandleOutputs {
                shapes: &mut layered.shapes,
                fill_styles0: &mut layered.fill_styles0,
                fill_styles1: &mut layered.fill_styles1,
                line_styles: &mut layered.line_styles,
                layers: &mut layered.layers,
                fill_style_layers: &mut layered.fill_style_layers,
                line_style_layers: &mut layered.line_style_layers,
            },
        );
        if fix_shapes {
            fix_switched_fills(FixSwitchedFillsInputs {
                shape_num,
                records,
                fill_styles: base_fill_styles,
                line_styles: base_line_styles,
                shapes: &mut layered.shapes,
                fill_styles0: &mut layered.fill_styles0,
                fill_styles1: &mut layered.fill_styles1,
                layers: &layered.layers,
            });
            super::shape_fixer_sweep::detect_overlapping_edges(
                &mut layered.shapes,
                &layered.fill_styles0,
                &layered.fill_styles1,
                &layered.layers,
                was_small,
            );
        }
        if tiny_fill_loop_span > 0.0 {
            super::shape_fixer_tiny::remove_tiny_fill_loops(
                &mut layered.shapes,
                tiny_fill_loop_span,
            );
        }
        combine_layers(&layered)
    }
}
