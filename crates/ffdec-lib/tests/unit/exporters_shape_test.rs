// SPDX-License-Identifier: LGPL-3.0-or-later
//! SVG shape exporter tests: edge reversal, edge-map
//! construction, solid fill/stroke SVG emission. FLEX-157
//! lane=exporters; relocated from inline `#[cfg(test)]`
//! modules per the layout gate — assertions unchanged.

mod i_edge_tests {
    use ffdec_lib::flash::exporters::shape::i_edge::IEdge;

    #[test]
    fn reverse_swaps_endpoints() {
        let e = IEdge::Curved {
            from_x: 0,
            from_y: 0,
            control_x: 20,
            control_y: 40,
            to_x: 60,
            to_y: 80,
            line_style_idx: 2,
            fill_style_idx: 3,
        };
        let r = e.reverse_with_new_fill_style(9);
        assert_eq!(r.from_x(), 60);
        assert_eq!(r.to_x(), 0);
        assert_eq!(r.control_x(), 20);
        assert_eq!(r.fill_style_idx(), 9);
        assert_eq!(r.reverse().fill_style_idx(), 9);
        let s = e.same_with_new_fill_style(7);
        assert_eq!(s.from_x(), 0);
        assert_eq!(s.fill_style_idx(), 7);
    }
}

mod shape_export_data_tests {
    use ffdec_lib::flash::exporters::shape::shape_export_data::{
        ShapeExportData, ShapeInput, build_shape_export_data,
    };
    use ffdec_lib::flash::types::fill_style::FillStyle;
    use ffdec_lib::flash::types::fill_style_array::FillStyleArray;
    use ffdec_lib::flash::types::line_style_array::LineStyleArray;
    use ffdec_lib::flash::types::rgba::Rgba;
    use ffdec_lib::flash::types::shape_with_style::ShapeWithStyle;
    use ffdec_lib::flash::types::shaperecords::curved_edge_record::CurvedEdgeRecord;
    use ffdec_lib::flash::types::shaperecords::end_shape_record::EndShapeRecord;
    use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;
    use ffdec_lib::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
    use ffdec_lib::flash::types::shaperecords::style_change_record::StyleChangeRecord;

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

mod export_paths_tests {
    use ffdec_lib::flash::exporters::shape::export_paths::export_shape_group;
    use ffdec_lib::flash::exporters::shape::shape_export_data::{
        ShapeExportData, ShapeInput, build_shape_export_data,
    };
    use ffdec_lib::flash::exporters::shape::svg_shape_exporter::SvgShapeExporter;
    use ffdec_lib::flash::types::fill_style::FillStyle;
    use ffdec_lib::flash::types::fill_style_array::FillStyleArray;
    use ffdec_lib::flash::types::line_style::LineStyle;
    use ffdec_lib::flash::types::line_style_array::LineStyleArray;
    use ffdec_lib::flash::types::rgba::Rgba;
    use ffdec_lib::flash::types::shape_with_style::ShapeWithStyle;
    use ffdec_lib::flash::types::shaperecords::end_shape_record::EndShapeRecord;
    use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;
    use ffdec_lib::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
    use ffdec_lib::flash::types::shaperecords::style_change_record::StyleChangeRecord;

    fn square(fill: Rgba, stroke: Option<Rgba>) -> ShapeWithStyle {
        let sc = StyleChangeRecord {
            state_fill_style1: true,
            fill_style1: 1,
            state_line_style: stroke.is_some(),
            line_style: i32::from(stroke.is_some()),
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
        ShapeWithStyle {
            fill_styles: FillStyleArray {
                fill_styles: vec![FillStyle {
                    fill_style_type: FillStyle::SOLID,
                    in_shape3: false,
                    color: Some(fill),
                    gradient_matrix: None,
                    gradient: None,
                    bitmap_id: 0,
                    bitmap_matrix: None,
                }],
            },
            line_styles: LineStyleArray::V1(match stroke {
                Some(c) => vec![LineStyle {
                    width: 20,
                    color: Some(c),
                }],
                None => Vec::new(),
            }),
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
        }
    }

    #[test]
    fn solid_fill_path_emits_svg() {
        let red = Rgba {
            red: 255,
            green: 0,
            blue: 0,
            alpha: 255,
        };
        let shape = square(red, None);
        let data: ShapeExportData = build_shape_export_data(1, ShapeInput::WithStyle(&shape));
        let mut ex = SvgShapeExporter::new(0, 5, 1.0, None);
        export_shape_group(&mut ex, &data, 0, &mut |_| None);
        assert_eq!(ex.paths.len(), 1);
        let p = &ex.paths[0];
        assert!(p.contains("fill=\"#ff0000\""), "got {p}");
        assert!(
            p.contains("d=\"M0.0 0.0 L20.0 0.0 20.0 20.0 0.0 20.0 0.0 0.0\""),
            "got {p}"
        );
        assert!(p.contains("fill-rule=\"evenodd\""), "got {p}");
    }

    #[test]
    fn stroke_path_emits_and_closes() {
        let red = Rgba {
            red: 255,
            green: 0,
            blue: 0,
            alpha: 255,
        };
        let blue = Rgba {
            red: 0,
            green: 0,
            blue: 255,
            alpha: 255,
        };
        let shape = square(red, Some(blue));
        let data = build_shape_export_data(1, ShapeInput::WithStyle(&shape));
        let mut ex = SvgShapeExporter::new(1, 5, 1.0, None);
        export_shape_group(&mut ex, &data, 0, &mut |_| None);
        assert_eq!(ex.paths.len(), 2);
        let stroke = &ex.paths[1];
        assert!(stroke.contains("stroke=\"#0000ff\""), "got {stroke}");
        assert!(stroke.contains("stroke-width=\"1.0\""), "got {stroke}");
        assert!(stroke.ends_with("Z\"/>"), "got {stroke}");
    }
}
