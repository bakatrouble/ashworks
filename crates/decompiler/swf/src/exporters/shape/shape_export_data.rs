// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of the edge-map construction in
//! `ShapeExporterBase.java`
//! (`flash/exporters/shape/ShapeExporterBase.java:80-140,184-330,503-693`)
//! plus the `commonshape/LineStyle.java` adapter. Produces
//! grouped fill/line paths (Java `ShapeExportData`,
//! `flash/exporters/shape/ShapeExportData.java`) that the SVG
//! exporter consumes. The Java cache (`SWF` shape-export
//! cache) is not modeled — callers recompute or cache.

use crate::types::fill_style::FillStyle;
use crate::types::shape::Shape;
use crate::types::shape_with_style::ShapeWithStyle;
use crate::types::shaperecords::shape_record::ShapeRecord;
use crate::types::shaperecords::{CurvedEdgeRecord, StraightEdgeRecord, StyleChangeRecord};

use std::collections::HashMap;

use super::edge_map::{EdgeMap, clean_edge_map, create_path_from_edge_map, process_sub_path};
use super::export_line_style::ExportLineStyle;
use super::i_edge::IEdge;
use crate::types::line_style_array::LineStyleArray;

/// Grouped export paths (Java `ShapeExportData`).
#[derive(Debug, Clone, Default)]
pub struct ShapeExportData {
    /// Fill style groups, one path list per group
    /// (Java `fillPaths`).
    pub fill_paths: Vec<Vec<IEdge>>,
    /// Line style groups (Java `linePaths`).
    pub line_paths: Vec<Vec<IEdge>>,
    /// Fill styles (Java `fillStyles`).
    pub fill_styles: Vec<FillStyle>,
    /// Line styles (Java `lineStyles`).
    pub line_styles: Vec<ExportLineStyle>,
}

/// Shape input for the edge-map builder (Java `SHAPE`).
#[derive(Debug, Clone, Copy)]
pub enum ShapeInput<'a> {
    /// Plain shape without styles (Java `SHAPE`).
    Plain(&'a Shape),
    /// Shape with style arrays (Java `SHAPEWITHSTYLE`).
    WithStyle(&'a ShapeWithStyle),
}

/// Line styles converted from either array flavour.
fn line_styles_of(styles: &LineStyleArray) -> Vec<ExportLineStyle> {
    match styles {
        LineStyleArray::V1(v) => v.iter().map(ExportLineStyle::from).collect(),
        LineStyleArray::V2(v) => v.iter().map(ExportLineStyle::from).collect(),
    }
}

/// Initial styles and records of a shape input.
fn shape_styles(shape: ShapeInput<'_>) -> (Vec<FillStyle>, Vec<ExportLineStyle>, &[ShapeRecord]) {
    let mut fill_styles: Vec<FillStyle> = Vec::new();
    let mut line_styles: Vec<ExportLineStyle> = Vec::new();
    let records: &[ShapeRecord] = match shape {
        ShapeInput::Plain(s) => &s.shape_records,
        ShapeInput::WithStyle(s) => {
            fill_styles.extend(s.fill_styles.fill_styles.iter().cloned());
            line_styles.extend(line_styles_of(&s.line_styles));
            &s.shape_records
        }
    };
    (fill_styles, line_styles, records)
}

/// All style indices reset to 0 starts a new group.
fn style_reset(sc: &StyleChangeRecord) -> bool {
    sc.state_line_style
        && sc.line_style == 0
        && sc.state_fill_style0
        && sc.fill_style0 == 0
        && sc.state_fill_style1
        && sc.fill_style1 == 0
}

/// Edge-map walk state.
struct EdgeWalk {
    fill_styles: Vec<FillStyle>,
    line_styles: Vec<ExportLineStyle>,
    fill_edge_maps: Vec<EdgeMap>,
    line_edge_maps: Vec<EdgeMap>,
    x_pos: i32,
    y_pos: i32,
    fill_style_idx_offset: i32,
    line_style_idx_offset: i32,
    current_fill0: i32,
    current_fill1: i32,
    current_line: i32,
    sub_path: Vec<IEdge>,
    current_fill_map: EdgeMap,
    current_line_map: EdgeMap,
}

impl EdgeWalk {
    /// Flushes the current sub-path into the edge maps.
    fn flush_sub_path(&mut self) {
        let sub_path = std::mem::take(&mut self.sub_path);
        process_sub_path(
            &sub_path,
            self.current_line,
            self.current_fill0,
            self.current_fill1,
            &mut self.current_fill_map,
            &mut self.current_line_map,
        );
    }

    /// Applies new styles of a style change.
    fn apply_new_styles(&mut self, sc: &StyleChangeRecord) {
        self.fill_style_idx_offset = i32::try_from(self.fill_styles.len()).unwrap_or(0);
        self.line_style_idx_offset = i32::try_from(self.line_styles.len()).unwrap_or(0);
        if let Some(fa) = &sc.fill_styles {
            self.fill_styles.extend(fa.fill_styles.iter().cloned());
        }
        if let Some(la) = &sc.line_styles {
            self.line_styles.extend(line_styles_of(la));
        }
    }

    /// Style-change record step.
    fn style_change(&mut self, sc: &StyleChangeRecord) {
        if sc.state_line_style || sc.state_fill_style0 || sc.state_fill_style1 {
            self.flush_sub_path();
        }
        if sc.state_new_styles {
            self.apply_new_styles(sc);
        }
        if style_reset(sc) {
            clean_edge_map(&mut self.current_fill_map);
            clean_edge_map(&mut self.current_line_map);
            self.fill_edge_maps
                .push(std::mem::take(&mut self.current_fill_map));
            self.line_edge_maps
                .push(std::mem::take(&mut self.current_line_map));
            self.current_line = 0;
            self.current_fill0 = 0;
            self.current_fill1 = 0;
        } else {
            if sc.state_line_style {
                self.current_line = sc.line_style;
                if self.current_line > 0 {
                    self.current_line += self.line_style_idx_offset;
                }
            }
            if sc.state_fill_style0 {
                self.current_fill0 = sc.fill_style0;
                if self.current_fill0 > 0 {
                    self.current_fill0 += self.fill_style_idx_offset;
                }
            }
            if sc.state_fill_style1 {
                self.current_fill1 = sc.fill_style1;
                if self.current_fill1 > 0 {
                    self.current_fill1 += self.fill_style_idx_offset;
                }
            }
        }
        if sc.state_move_to {
            self.x_pos = sc.move_delta_x;
            self.y_pos = sc.move_delta_y;
        }
    }

    /// Straight-edge record step.
    fn straight(&mut self, se: &StraightEdgeRecord) {
        let from_x = self.x_pos;
        let from_y = self.y_pos;
        if se.general_line_flag {
            self.x_pos = self.x_pos.wrapping_add(se.delta_x);
            self.y_pos = self.y_pos.wrapping_add(se.delta_y);
        } else if se.vert_line_flag {
            self.y_pos = self.y_pos.wrapping_add(se.delta_y);
        } else {
            self.x_pos = self.x_pos.wrapping_add(se.delta_x);
        }
        self.sub_path.push(IEdge::Straight {
            from_x,
            from_y,
            to_x: self.x_pos,
            to_y: self.y_pos,
            line_style_idx: self.current_line,
            fill_style_idx: self.current_fill1,
        });
    }

    /// Curved-edge record step.
    fn curved(&mut self, ce: &CurvedEdgeRecord) {
        let from_x = self.x_pos;
        let from_y = self.y_pos;
        let control_x = self.x_pos.wrapping_add(ce.control_delta_x);
        let control_y = self.y_pos.wrapping_add(ce.control_delta_y);
        self.x_pos = control_x.wrapping_add(ce.anchor_delta_x);
        self.y_pos = control_y.wrapping_add(ce.anchor_delta_y);
        self.sub_path.push(IEdge::Curved {
            from_x,
            from_y,
            control_x,
            control_y,
            to_x: self.x_pos,
            to_y: self.y_pos,
            line_style_idx: self.current_line,
            fill_style_idx: self.current_fill1,
        });
    }

    /// End record step.
    fn end_record(&mut self) {
        self.flush_sub_path();
        clean_edge_map(&mut self.current_fill_map);
        clean_edge_map(&mut self.current_line_map);
        self.fill_edge_maps
            .push(std::mem::take(&mut self.current_fill_map));
        self.line_edge_maps
            .push(std::mem::take(&mut self.current_line_map));
    }

    /// Builds the grouped export paths.
    fn finish(self) -> ShapeExportData {
        let count = self.line_edge_maps.len();
        let mut fill_paths = Vec::with_capacity(count);
        let mut line_paths = Vec::with_capacity(count);
        for i in 0..count {
            fill_paths.push(create_path_from_edge_map(&self.fill_edge_maps[i]));
            line_paths.push(create_path_from_edge_map(&self.line_edge_maps[i]));
        }
        ShapeExportData {
            fill_paths,
            line_paths,
            fill_styles: self.fill_styles,
            line_styles: self.line_styles,
        }
    }
}

/// Build export data (Java `ShapeExporterBase` constructor
/// core, lines 80-140 + `createEdgeMaps` lines 184-282).
/// `shape_num` is the SWF shape version (<= 3 selects v1 line
/// styles). Malformed record streams stop at the last good
/// record like the Java catch-all around `createEdgeMaps`.
#[must_use]
pub fn build_shape_export_data(_shape_num: i32, shape: ShapeInput<'_>) -> ShapeExportData {
    let (fill_styles, line_styles, records) = shape_styles(shape);
    let mut walk = EdgeWalk {
        fill_styles,
        line_styles,
        fill_edge_maps: Vec::new(),
        line_edge_maps: Vec::new(),
        x_pos: 0,
        y_pos: 0,
        fill_style_idx_offset: 0,
        line_style_idx_offset: 0,
        current_fill0: 0,
        current_fill1: 0,
        current_line: 0,
        sub_path: Vec::new(),
        current_fill_map: HashMap::new(),
        current_line_map: HashMap::new(),
    };
    for record in records {
        match record {
            ShapeRecord::StyleChange(sc) => walk.style_change(sc),
            ShapeRecord::Straight(se) => walk.straight(se),
            ShapeRecord::Curved(ce) => walk.curved(ce),
            ShapeRecord::End(_) => walk.end_record(),
        }
    }
    walk.finish()
}
