// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of the edge-map construction in
//! `ShapeExporterBase.java`
//! (`flash/exporters/shape/ShapeExporterBase.java:80-140,184-330,503-693`)
//! plus the `commonshape/LineStyle.java` adapter. Produces
//! grouped fill/line paths (Java `ShapeExportData`,
//! `flash/exporters/shape/ShapeExportData.java`) that the SVG
//! exporter consumes. The Java cache (`SWF` shape-export
//! cache) is not modeled — callers recompute or cache.

use crate::flash::types::fill_style::FillStyle;
use crate::flash::types::shape::Shape;
use crate::flash::types::shape_with_style::ShapeWithStyle;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;

use std::collections::HashMap;

use super::edge_map::{EdgeMap, clean_edge_map, create_path_from_edge_map, process_sub_path};
use super::export_line_style::ExportLineStyle;
use super::i_edge::IEdge;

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

/// Build export data (Java `ShapeExporterBase` constructor
/// core, lines 80-140 + `createEdgeMaps` lines 184-282).
/// `shape_num` is the SWF shape version (<= 3 selects v1 line
/// styles). Malformed record streams stop at the last good
/// record like the Java catch-all around `createEdgeMaps`.
#[must_use]
#[allow(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "single Java createEdgeMaps port (record walk + group management)"
)]
pub fn build_shape_export_data(_shape_num: i32, shape: ShapeInput<'_>) -> ShapeExportData {
    let mut fill_styles: Vec<FillStyle> = Vec::new();
    let mut line_styles: Vec<ExportLineStyle> = Vec::new();
    let records: &[ShapeRecord] = match shape {
        ShapeInput::Plain(s) => &s.shape_records,
        ShapeInput::WithStyle(s) => {
            fill_styles.extend(s.fill_styles.fill_styles.iter().cloned());
            match &s.line_styles {
                crate::flash::types::line_style_array::LineStyleArray::V1(v) => {
                    line_styles.extend(v.iter().map(ExportLineStyle::from));
                }
                crate::flash::types::line_style_array::LineStyleArray::V2(v) => {
                    line_styles.extend(v.iter().map(ExportLineStyle::from));
                }
            }
            &s.shape_records
        }
    };

    let mut fill_edge_maps: Vec<EdgeMap> = Vec::new();
    let mut line_edge_maps: Vec<EdgeMap> = Vec::new();
    let mut x_pos: i32 = 0;
    let mut y_pos: i32 = 0;
    let mut fill_style_idx_offset: i32 = 0;
    let mut line_style_idx_offset: i32 = 0;
    let mut current_fill0: i32 = 0;
    let mut current_fill1: i32 = 0;
    let mut current_line: i32 = 0;
    let mut sub_path: Vec<IEdge> = Vec::new();
    let mut current_fill_map: EdgeMap = HashMap::new();
    let mut current_line_map: EdgeMap = HashMap::new();

    for record in records {
        match record {
            ShapeRecord::StyleChange(sc) => {
                if sc.state_line_style || sc.state_fill_style0 || sc.state_fill_style1 {
                    process_sub_path(
                        &sub_path,
                        current_line,
                        current_fill0,
                        current_fill1,
                        &mut current_fill_map,
                        &mut current_line_map,
                    );
                    sub_path = Vec::new();
                }
                if sc.state_new_styles {
                    fill_style_idx_offset = i32::try_from(fill_styles.len()).unwrap_or(0);
                    line_style_idx_offset = i32::try_from(line_styles.len()).unwrap_or(0);
                    if let Some(fa) = &sc.fill_styles {
                        fill_styles.extend(fa.fill_styles.iter().cloned());
                    }
                    if let Some(la) = &sc.line_styles {
                        match la {
                            crate::flash::types::line_style_array::LineStyleArray::V1(v) => {
                                line_styles.extend(v.iter().map(ExportLineStyle::from));
                            }
                            crate::flash::types::line_style_array::LineStyleArray::V2(v) => {
                                line_styles.extend(v.iter().map(ExportLineStyle::from));
                            }
                        }
                    }
                }
                // All style indices reset to 0 starts a new group
                // (Java: stateLineStyle && lineStyle == 0 && ...).
                let reset = sc.state_line_style
                    && sc.line_style == 0
                    && sc.state_fill_style0
                    && sc.fill_style0 == 0
                    && sc.state_fill_style1
                    && sc.fill_style1 == 0;
                if reset {
                    clean_edge_map(&mut current_fill_map);
                    clean_edge_map(&mut current_line_map);
                    fill_edge_maps.push(std::mem::take(&mut current_fill_map));
                    line_edge_maps.push(std::mem::take(&mut current_line_map));
                    current_line = 0;
                    current_fill0 = 0;
                    current_fill1 = 0;
                } else {
                    if sc.state_line_style {
                        current_line = sc.line_style;
                        if current_line > 0 {
                            current_line += line_style_idx_offset;
                        }
                    }
                    if sc.state_fill_style0 {
                        current_fill0 = sc.fill_style0;
                        if current_fill0 > 0 {
                            current_fill0 += fill_style_idx_offset;
                        }
                    }
                    if sc.state_fill_style1 {
                        current_fill1 = sc.fill_style1;
                        if current_fill1 > 0 {
                            current_fill1 += fill_style_idx_offset;
                        }
                    }
                }
                if sc.state_move_to {
                    x_pos = sc.move_delta_x;
                    y_pos = sc.move_delta_y;
                }
            }
            ShapeRecord::Straight(se) => {
                let from_x = x_pos;
                let from_y = y_pos;
                if se.general_line_flag {
                    x_pos += se.delta_x;
                    y_pos += se.delta_y;
                } else if se.vert_line_flag {
                    y_pos += se.delta_y;
                } else {
                    x_pos += se.delta_x;
                }
                sub_path.push(IEdge::Straight {
                    from_x,
                    from_y,
                    to_x: x_pos,
                    to_y: y_pos,
                    line_style_idx: current_line,
                    fill_style_idx: current_fill1,
                });
            }
            ShapeRecord::Curved(ce) => {
                let from_x = x_pos;
                let from_y = y_pos;
                let control_x = x_pos + ce.control_delta_x;
                let control_y = y_pos + ce.control_delta_y;
                x_pos = control_x + ce.anchor_delta_x;
                y_pos = control_y + ce.anchor_delta_y;
                sub_path.push(IEdge::Curved {
                    from_x,
                    from_y,
                    control_x,
                    control_y,
                    to_x: x_pos,
                    to_y: y_pos,
                    line_style_idx: current_line,
                    fill_style_idx: current_fill1,
                });
            }
            ShapeRecord::End(_) => {
                process_sub_path(
                    &sub_path,
                    current_line,
                    current_fill0,
                    current_fill1,
                    &mut current_fill_map,
                    &mut current_line_map,
                );
                clean_edge_map(&mut current_fill_map);
                clean_edge_map(&mut current_line_map);
                fill_edge_maps.push(std::mem::take(&mut current_fill_map));
                line_edge_maps.push(std::mem::take(&mut current_line_map));
            }
        }
    }

    let count = line_edge_maps.len();
    let mut fill_paths = Vec::with_capacity(count);
    let mut line_paths = Vec::with_capacity(count);
    for i in 0..count {
        fill_paths.push(create_path_from_edge_map(&fill_edge_maps[i]));
        line_paths.push(create_path_from_edge_map(&line_edge_maps[i]));
    }
    ShapeExportData {
        fill_paths,
        line_paths,
        fill_styles,
        line_styles,
    }
}

#[cfg(test)]
mod tests {
    use super::{ShapeExportData, ShapeInput, build_shape_export_data};
    use crate::flash::types::fill_style::FillStyle;
    use crate::flash::types::fill_style_array::FillStyleArray;
    use crate::flash::types::line_style_array::LineStyleArray;
    use crate::flash::types::rgba::Rgba;
    use crate::flash::types::shape_with_style::ShapeWithStyle;
    use crate::flash::types::shaperecords::curved_edge_record::CurvedEdgeRecord;
    use crate::flash::types::shaperecords::end_shape_record::EndShapeRecord;
    use crate::flash::types::shaperecords::shape_record::ShapeRecord;
    use crate::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
    use crate::flash::types::shaperecords::style_change_record::StyleChangeRecord;

    fn solid(r: i32, g: i32, b: i32) -> FillStyle {
        FillStyle {
            fill_style_type: FillStyle::SOLID,
            in_shape3: false,
            color: Some(Rgba {
                red: r,
                green: g,
                blue: b,
                alpha: 255,
            }),
            gradient_matrix: None,
            gradient: None,
            bitmap_id: 0,
            bitmap_matrix: None,
        }
    }

    #[test]
    fn square_with_fill_and_no_stroke() {
        // StyleChange(fill1=1, move 0,0), square 20x20 twips*20.
        let sc = StyleChangeRecord {
            state_fill_style1: true,
            fill_style1: 1,
            state_move_to: true,
            ..StyleChangeRecord::default()
        };
        let straight = |dx: i32, dy: i32| {
            ShapeRecord::Straight(StraightEdgeRecord {
                num_bits: 0,
                general_line_flag: true,
                vert_line_flag: false,
                delta_x: dx,
                delta_y: dy,
            })
        };
        let shape = ShapeWithStyle {
            fill_styles: FillStyleArray {
                fill_styles: vec![solid(255, 0, 0)],
            },
            line_styles: LineStyleArray::V1(vec![]),
            num_fill_bits: 0,
            num_line_bits: 0,
            shape_records: vec![
                ShapeRecord::StyleChange(sc),
                straight(400, 0),
                straight(0, 400),
                straight(-400, 0),
                straight(0, -400),
                ShapeRecord::End(EndShapeRecord::default()),
            ],
        };
        let data: ShapeExportData = build_shape_export_data(1, ShapeInput::WithStyle(&shape));
        assert_eq!(data.fill_styles.len(), 1);
        assert_eq!(data.fill_paths.len(), 1);
        assert_eq!(data.fill_paths[0].len(), 4);
        assert_eq!(data.fill_paths[0][0].from_x(), 0);
        assert_eq!(data.fill_paths[0][3].to_y(), 0);
        assert!(data.line_paths[0].is_empty());
    }

    #[test]
    fn curved_edge_control_point() {
        let sc = StyleChangeRecord {
            state_fill_style1: true,
            fill_style1: 1,
            state_move_to: true,
            ..StyleChangeRecord::default()
        };
        let mut shape = ShapeWithStyle {
            fill_styles: FillStyleArray {
                fill_styles: vec![solid(0, 255, 0)],
            },
            line_styles: LineStyleArray::V1(vec![]),
            ..Default::default()
        };
        shape.shape_records = vec![
            ShapeRecord::StyleChange(sc),
            ShapeRecord::Curved(CurvedEdgeRecord {
                num_bits: 0,
                control_delta_x: 100,
                control_delta_y: 200,
                anchor_delta_x: 100,
                anchor_delta_y: 0,
            }),
            ShapeRecord::End(EndShapeRecord::default()),
        ];
        let data = build_shape_export_data(3, ShapeInput::WithStyle(&shape));
        let e = data.fill_paths[0][0];
        assert_eq!((e.control_x(), e.control_y()), (100, 200));
        assert_eq!((e.to_x(), e.to_y()), (200, 200));
    }
}
