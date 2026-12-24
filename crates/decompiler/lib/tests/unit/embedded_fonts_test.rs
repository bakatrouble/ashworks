// SPDX-License-Identifier: LGPL-3.0-or-later
//! Font exporter tests:
//! TTF synthesis from DefineFont2/3 outlines
//! (glyph count, cmap, advances, outline
//! points via ttf-parser), PUA remapping,
//! layout fallback, Font4 CFF passthrough,
//! and end-to-end embedded-export naming.

use ffdec_swf::exporters::font_exporter::{FontTagRef, export_font_ttf};
use ffdec_swf::exporters::font4_exporter::{export_font4_cff, font4_export_file_name};
use ffdec_swf::numconv::byte_array_range::ByteArrayRange;
use ffdec_swf::swf::Swf;
use ffdec_swf::tags::define_font2_tag::DefineFont2Tag;
use ffdec_swf::tags::define_font3_tag::DefineFont3Tag;
use ffdec_swf::tags::define_font4_tag::DefineFont4Tag;
use ffdec_swf::types::shape::Shape;
use ffdec_swf::types::shaperecords::curved_edge_record::CurvedEdgeRecord;
use ffdec_swf::types::shaperecords::shape_record::ShapeRecord;
use ffdec_swf::types::shaperecords::straight_edge_record::StraightEdgeRecord;
use ffdec_swf::types::shaperecords::style_change_record::StyleChangeRecord;

use super::as3_script_exporter_test::{file_attributes_as3, swf_with_tags};

#[derive(Default)]
struct Collector {
    events: Vec<String>,
}

impl ttf_parser::OutlineBuilder for Collector {
    fn move_to(&mut self, x: f32, y: f32) {
        self.events.push(format!("M{x:.0},{y:.0}"));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.events.push(format!("L{x:.0},{y:.0}"));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32) {
        self.events
            .push(format!("Q{x1:.0},{y1:.0} {x2:.0},{y2:.0}"));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x3: f32, y3: f32) {
        self.events
            .push(format!("C{x1:.0},{y1:.0} {x2:.0},{y2:.0} {x3:.0},{y3:.0}"));
    }
    fn close(&mut self) {
        self.events.push("Z".to_string());
    }
}

pub(super) fn outline_events(
    face: &ttf_parser::Face<'_>,
    glyph: ttf_parser::GlyphId,
) -> Vec<String> {
    let mut collector = Collector::default();
    face.outline_glyph(glyph, &mut collector);
    collector.events
}

fn move_record(x: i32, y: i32) -> ShapeRecord {
    ShapeRecord::StyleChange(StyleChangeRecord {
        state_move_to: true,
        move_delta_x: x,
        move_delta_y: y,
        ..Default::default()
    })
}

fn line_record(dx: i32, dy: i32) -> ShapeRecord {
    ShapeRecord::Straight(StraightEdgeRecord {
        delta_x: dx,
        delta_y: dy,
        ..Default::default()
    })
}

fn curve_record(cdx: i32, cdy: i32, adx: i32, ady: i32) -> ShapeRecord {
    ShapeRecord::Curved(CurvedEdgeRecord {
        control_delta_x: cdx,
        control_delta_y: cdy,
        anchor_delta_x: adx,
        anchor_delta_y: ady,
        ..Default::default()
    })
}

/// Rectangle glyph scaled by `scale`:
/// move (0,0), lines (100,0) (0,200) (-100,0) (0,-200).
fn rect_glyph(scale: i32) -> Shape {
    Shape {
        shape_records: vec![
            move_record(0, 0),
            line_record(100 * scale, 0),
            line_record(0, 200 * scale),
            line_record(-100 * scale, 0),
            line_record(0, -200 * scale),
        ],
        ..Default::default()
    }
}

/// Curve glyph scaled by `scale`:
/// move (0,0), quad control (50,100) anchor (100,100).
fn curve_glyph(scale: i32) -> Shape {
    Shape {
        shape_records: vec![
            move_record(0, 0),
            curve_record(50 * scale, 100 * scale, 50 * scale, 0),
        ],
        ..Default::default()
    }
}

fn minimal_swf() -> Swf {
    swf_with_tags(&[file_attributes_as3()])
}

#[test]
fn font2_ttf_round_trips_metrics_and_outlines() {
    let swf = minimal_swf();
    let mut tag = DefineFont2Tag::new();
    tag.font_id = 7;
    tag.font_name = "TestFont".to_string();
    tag.font_flags_has_layout = true;
    tag.font_flags_italic = true;
    tag.font_flags_wide_codes = true;
    tag.font_ascent = 800;
    tag.font_descent = 200;
    tag.glyph_shape_table = vec![Shape::default(), rect_glyph(1), curve_glyph(1)];
    tag.code_table = vec![0, 65, 66];
    tag.font_advance_table = vec![500, 700, 650];

    let font_ref = FontTagRef::DefineFont2(&tag);
    let bytes = export_font_ttf(&swf, &font_ref).expect("ttf bytes");
    let face = ttf_parser::Face::parse(&bytes, 0).expect("ttf parses");
    assert_eq!(face.units_per_em(), 1024);
    assert_eq!(face.number_of_glyphs(), 3);
    assert_eq!(face.ascender(), 800);
    assert_eq!(face.descender(), 200);

    let a = face.glyph_index('A').expect("A mapped");
    let b = face.glyph_index('B').expect("B mapped");
    assert_eq!(a.0, 1);
    assert_eq!(b.0, 2);
    assert_eq!(face.glyph_hor_advance(a), Some(700));
    assert_eq!(face.glyph_hor_advance(b), Some(650));

    // Y flips: SWF (100,200) becomes TTF (100,-200).
    // ttf-parser closes the contour with a line
    // back to the start point, then `close`.
    assert_eq!(
        outline_events(&face, a),
        vec![
            "M0,0",
            "L100,0",
            "L100,-200",
            "L0,-200",
            "L0,0",
            "L0,0",
            "Z"
        ]
    );
    assert_eq!(
        outline_events(&face, b),
        vec!["M0,0", "Q50,-100 100,-100", "L0,0", "Z"]
    );
}

#[test]
fn font3_twips_scale_to_same_units() {
    let swf = minimal_swf();
    let mut tag = DefineFont3Tag::new();
    tag.font_id = 8;
    tag.font_name = "TwipFont".to_string();
    tag.font_flags_has_layout = true;
    tag.font_ascent = 16_000;
    tag.font_descent = 4_000;
    tag.glyph_shape_table = vec![Shape::default(), rect_glyph(20), curve_glyph(20)];
    tag.code_table = vec![0, 65, 66];
    tag.font_advance_table = vec![10_000, 14_000, 13_000];

    let font_ref = FontTagRef::DefineFont3(&tag);
    let bytes = export_font_ttf(&swf, &font_ref).expect("ttf bytes");
    let face = ttf_parser::Face::parse(&bytes, 0).expect("ttf parses");
    assert_eq!(face.ascender(), 800);
    assert_eq!(face.descender(), 200);
    let a = face.glyph_index('A').expect("A mapped");
    assert_eq!(face.glyph_hor_advance(a), Some(700));
    assert_eq!(
        outline_events(&face, a),
        vec![
            "M0,0",
            "L100,0",
            "L100,-200",
            "L0,-200",
            "L0,0",
            "L0,0",
            "Z"
        ]
    );
}

#[test]
fn font_without_layout_falls_back_to_bounds_advances() {
    let swf = minimal_swf();
    let mut tag = DefineFont2Tag::new();
    tag.font_id = 9;
    tag.font_name = "NoLayout".to_string();
    tag.glyph_shape_table = vec![Shape::default(), rect_glyph(1)];
    tag.code_table = vec![0, 65];

    let font_ref = FontTagRef::DefineFont2(&tag);
    let bytes = export_font_ttf(&swf, &font_ref).expect("ttf bytes");
    let face = ttf_parser::Face::parse(&bytes, 0).expect("ttf parses");
    let a = face.glyph_index('A').expect("A mapped");
    // width 100 / divider 1 + 100 (Java fallback).
    assert_eq!(face.glyph_hor_advance(a), Some(200));
    let notdef = ttf_parser::GlyphId(0);
    assert_eq!(face.glyph_hor_advance(notdef), Some(100));
}

#[test]
fn duplicate_codes_remap_to_pua() {
    let swf = minimal_swf();
    let mut tag = DefineFont2Tag::new();
    tag.font_id = 10;
    tag.font_name = "Dup".to_string();
    tag.font_flags_has_layout = true;
    tag.glyph_shape_table = vec![Shape::default(), rect_glyph(1), curve_glyph(1)];
    tag.code_table = vec![0, 65, 65];
    tag.font_advance_table = vec![500, 700, 650];

    let font_ref = FontTagRef::DefineFont2(&tag);
    let bytes = export_font_ttf(&swf, &font_ref).expect("ttf bytes");
    let face = ttf_parser::Face::parse(&bytes, 0).expect("ttf parses");
    assert_eq!(face.glyph_index('A').map(|g| g.0), Some(1));
    assert_eq!(face.glyph_index('\u{E000}').map(|g| g.0), Some(2));
}

#[test]
fn font_glyph0_real_char_shifts_behind_notdef() {
    // Fonts without a `.notdef` at glyph 0 (e.g. a CJK subset
    // starting at U+30A4): the exported cmap must still map
    // glyph 0's character (readers treat gid-0 as missing).
    let swf = minimal_swf();
    let mut tag = DefineFont2Tag::new();
    tag.font_id = 12;
    tag.font_name = "NoNotdef".to_string();
    tag.font_flags_has_layout = true;
    tag.font_flags_wide_codes = true;
    tag.font_ascent = 800;
    tag.font_descent = 200;
    tag.glyph_shape_table = vec![rect_glyph(1), curve_glyph(1)];
    tag.code_table = vec![0x30A4, 65];
    tag.font_advance_table = vec![700, 650];

    let font_ref = FontTagRef::DefineFont2(&tag);
    let bytes = export_font_ttf(&swf, &font_ref).expect("ttf bytes");
    let face = ttf_parser::Face::parse(&bytes, 0).expect("ttf parses");
    assert_eq!(face.number_of_glyphs(), 3, "synthetic .notdef prepended");
    assert_eq!(
        face.glyph_index('\u{30A4}').map(|g| g.0),
        Some(1),
        "glyph-0 char maps behind .notdef"
    );
    assert_eq!(face.glyph_index('A').map(|g| g.0), Some(2));
}

#[test]
fn font_without_glyphs_produces_no_file() {
    let swf = minimal_swf();
    let tag = DefineFont2Tag::new();
    assert!(export_font_ttf(&swf, &FontTagRef::DefineFont2(&tag)).is_none());
}

#[test]
fn font4_cff_passthrough_and_name() {
    let mut tag = DefineFont4Tag::new();
    tag.font_id = 11;
    tag.font_name = "CffFont".to_string();
    tag.export_name = Some("ExpF4".to_string());
    tag.class_names = vec!["pack.F4".to_string()];
    tag.font_flags_has_font_data = true;
    tag.font_data = ByteArrayRange::new(vec![1, 0, 4, 2, 9, 9, 9].into());

    assert_eq!(export_font4_cff(&tag), Some(vec![1, 0, 4, 2, 9, 9, 9]));
    // No font-name suffix for Font4 (Java
    // DefineFont4Tag has no export-name override).
    assert_eq!(font4_export_file_name(&tag), "11_ExpF4_pack.F4.cff");

    tag.font_flags_has_font_data = false;
    assert!(export_font4_cff(&tag).is_none());
}
