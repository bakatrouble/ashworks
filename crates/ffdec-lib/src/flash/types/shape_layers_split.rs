// SPDX-License-Identifier: LGPL-3.0-or-later
//! Walk state of `shape_layers::ShapeLayers::split`
//! (split for the layout limit).

use super::fill_style::FillStyle;
use super::line_style::LineStyle;
use super::line_style2::LineStyle2;
use super::shape_layers::{create_empty, finish_layer, layer_at, lines_v1, second_version_lines};
use super::shape_with_style::ShapeWithStyle;
use super::shaperecords::shape_record::ShapeRecord;
use super::shaperecords::style_change_record::StyleChangeRecord;

/// Mutable walk state of
/// `shape_layers::ShapeLayers::split`.
pub(super) struct SplitWalk {
    pub(super) shape_num: i32,
    pub(super) layers: Vec<ShapeWithStyle>,
    pub(super) bank_fills: Vec<FillStyle>,
    pub(super) lines: Vec<LineStyle>,
    pub(super) lines2: Vec<LineStyle2>,
    pub(super) fill_offset: i32,
    pub(super) line_offset: i32,
    pub(super) cur_fill0: i32,
    pub(super) cur_fill1: i32,
    pub(super) line_style: i32,
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) has_edges: bool,
    pub(super) layer: ShapeWithStyle,
}

impl SplitWalk {
    pub(super) fn process_style_change(&mut self, scr: &StyleChangeRecord) {
        let mut change = scr.clone();
        if change.state_new_styles {
            finish_layer(
                &mut self.layers,
                std::mem::replace(&mut self.layer, create_empty(self.shape_num)),
                self.has_edges,
                self.shape_num,
            );
            self.has_edges = false;
            self.fill_offset = i32::try_from(self.bank_fills.len()).unwrap_or(i32::MAX);
            self.line_offset = i32::try_from(if self.shape_num <= 3 {
                self.lines.len()
            } else {
                self.lines2.len()
            })
            .unwrap_or(i32::MAX);
            if let Some(fa) = &change.fill_styles {
                self.bank_fills.extend(fa.fill_styles.iter().cloned());
            }
            if self.shape_num <= 3 {
                if let Some(la) = &change.line_styles {
                    self.lines.extend(lines_v1(la));
                }
            } else if let Some(la) = &change.line_styles {
                self.lines2.extend(second_version_lines(la));
            }
        }
        if change.state_fill_style0 {
            self.cur_fill0 = if change.fill_style0 == 0 {
                0
            } else {
                change.fill_style0 + self.fill_offset
            };
            change.fill_style0 = self.cur_fill0;
        }
        if change.state_fill_style1 {
            self.cur_fill1 = if change.fill_style1 == 0 {
                0
            } else {
                change.fill_style1 + self.fill_offset
            };
            change.fill_style1 = self.cur_fill1;
        }
        if change.state_line_style {
            self.line_style = if change.line_style == 0 {
                0
            } else {
                change.line_style + self.line_offset
            };
            change.line_style = self.line_style;
        }
        if change.state_new_styles {
            self.layer = layer_at(
                self.shape_num,
                self.x,
                self.y,
                self.cur_fill0,
                self.cur_fill1,
                self.line_style,
            );
        } else {
            if change.state_move_to
                && !self.has_edges
                && let Some(ShapeRecord::StyleChange(start)) = self.layer.shape_records.first_mut()
            {
                start.state_move_to = false;
            }
            self.layer
                .shape_records
                .push(ShapeRecord::StyleChange(change));
        }
    }
}
