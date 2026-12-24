// SPDX-License-Identifier: LGPL-3.0-or-later
//! Instance color transforms in SWF -> XFL export:
//! a PlaceObject3 color transform (multipliers 0,
//! offsets 56/100/137, alpha multiplier 192/256)
//! must reach the exported instance `<color>`
//! values, not an empty `<Color/>` (the folded
//! `ColorTransform` getters return the terms
//! folded from `CXFORMWITHALPHA`).

use ffdec_swf::swf::Swf;
use ffdec_swf::tags::define_shape_tag::DefineShapeTag;
use ffdec_swf::tags::place_object3_tag::PlaceObject3Tag;
use ffdec_swf::tags::resolved_tag::ResolvedTag;
use ffdec_swf::types::cxform_with_alpha::CxformWithAlpha;
use ffdec_swf::types::fill_style::FillStyle;
use ffdec_swf::types::fill_style_array::FillStyleArray;
use ffdec_swf::types::line_style_array::LineStyleArray;
use ffdec_swf::types::rect::Rect;
use ffdec_swf::types::rgba::Rgba;
use ffdec_swf::types::shape_with_style::ShapeWithStyle;
use ffdec_swf::types::shaperecords::end_shape_record::EndShapeRecord;
use ffdec_swf::types::shaperecords::shape_record::ShapeRecord;
use ffdec_swf::types::shaperecords::straight_edge_record::StraightEdgeRecord;
use ffdec_swf::types::shaperecords::style_change_record::StyleChangeRecord;
use ffdec_xfl::xfl::export::convert_swf;
use ffdec_xfl::xfl::{FlaVersion, XflExportSettings};

fn tag_header(id: u16, len: usize) -> Vec<u8> {
    let code = (id << 6) | u16::try_from(len).unwrap_or(0);
    code.to_le_bytes().to_vec()
}

fn swf_with_tags(tags: &[(u16, &[u8])]) -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    for (id, payload) in tags {
        body.extend(tag_header(*id, payload.len()));
        body.extend_from_slice(payload);
    }
    body.extend(tag_header(0, 0));
    let mut out: Vec<u8> = Vec::new();
    out.extend(b"FWS");
    out.push(10);
    let total = 8 + 2 + 2 + 2 + body.len();
    out.extend(u32::try_from(total).unwrap_or(0).to_le_bytes());
    out.extend([0x08, 0x00]);
    out.extend(0x1800_u16.to_le_bytes());
    out.extend(2_u16.to_le_bytes());
    out.extend(body);
    out
}

const FILE_ATTRIBUTES: &[u8] = &[0x00, 0x00, 0x00, 0x00];

fn define_shape_payload(shape_id: i32) -> Vec<u8> {
    let mut shape = DefineShapeTag::new();
    shape.shape_id = shape_id;
    shape.shape_bounds = Rect::new(0, 200, 0, 200);
    shape.shapes = ShapeWithStyle {
        fill_styles: FillStyleArray {
            fill_styles: vec![FillStyle {
                fill_style_type: FillStyle::SOLID,
                color: Some(Rgba::new(255, 0, 0, 255)),
                ..FillStyle::default()
            }],
        },
        line_styles: LineStyleArray::V1(Vec::new()),
        num_fill_bits: 1,
        num_line_bits: 0,
        shape_records: vec![
            ShapeRecord::StyleChange(StyleChangeRecord {
                state_move_to: true,
                move_bits: 8,
                move_delta_x: 0,
                move_delta_y: 0,
                state_fill_style0: true,
                fill_style0: 1,
                ..StyleChangeRecord::default()
            }),
            ShapeRecord::Straight(StraightEdgeRecord {
                num_bits: 6,
                general_line_flag: true,
                delta_x: 200,
                delta_y: 0,
                ..StraightEdgeRecord::default()
            }),
            ShapeRecord::Straight(StraightEdgeRecord {
                num_bits: 6,
                general_line_flag: true,
                delta_x: -200,
                delta_y: 200,
                ..StraightEdgeRecord::default()
            }),
            ShapeRecord::Straight(StraightEdgeRecord {
                num_bits: 6,
                general_line_flag: true,
                delta_x: 0,
                delta_y: -200,
                ..StraightEdgeRecord::default()
            }),
            ShapeRecord::End(EndShapeRecord::default()),
        ],
    };
    ResolvedTag::DefineShape(shape)
        .get_data_bytes(10)
        .unwrap_or_else(|e| panic!("shape payload serializes: {e:?}"))
}

fn place_object3_with_tint() -> Vec<u8> {
    let mut cx = CxformWithAlpha::new();
    cx.has_mult_terms = true;
    cx.has_add_terms = true;
    cx.red_mult_term = 0;
    cx.green_mult_term = 0;
    cx.blue_mult_term = 0;
    cx.alpha_mult_term = 192;
    cx.red_add_term = 56;
    cx.green_add_term = 100;
    cx.blue_add_term = 137;
    cx.alpha_add_term = 0;
    let mut tag = PlaceObject3Tag::new();
    tag.depth = 1;
    tag.character_id = 10;
    tag.place_flag_has_character = true;
    tag.place_flag_has_color_transform = true;
    tag.color_transform = Some(cx);
    ResolvedTag::PlaceObject3(tag)
        .get_data_bytes(10)
        .unwrap_or_else(|e| panic!("place payload serializes: {e:?}"))
}

#[test]
fn instance_color_transform_reaches_xfl_element() {
    let shape = define_shape_payload(10);
    let place = place_object3_with_tint();
    let show_frame: &[u8] = &[];
    let bytes = swf_with_tags(&[
        (69, FILE_ATTRIBUTES),
        (2, &shape),
        (70, &place),
        (1, show_frame),
        (1, show_frame),
    ]);
    let swf = Swf::from_bytes(&bytes).expect("probe SWF parses");
    let export = convert_swf(
        &swf,
        XflExportSettings::default(),
        FlaVersion::Mx2004,
        "probe",
    )
    .expect("Mx2004 conversion succeeds");
    let timeline = &export.document.timelines[0];
    let colors: Vec<_> = timeline
        .layers
        .iter()
        .flat_map(|layer| &layer.frames)
        .flat_map(|frame| &frame.elements)
        .filter_map(|element| element.color.as_ref())
        .collect();
    assert!(
        !colors.is_empty() && colors.iter().all(|c| *c == colors[0]),
        "every tinted placement carries the transform: {colors:?}"
    );
    let color = colors[0];
    assert_eq!(color.red_multiplier, Some(0.0));
    assert_eq!(color.green_multiplier, Some(0.0));
    assert_eq!(color.blue_multiplier, Some(0.0));
    assert_eq!(color.alpha_multiplier, Some(0.75));
    assert_eq!(color.red_offset, Some(56.0));
    assert_eq!(color.green_offset, Some(100.0));
    assert_eq!(color.blue_offset, Some(137.0));
    assert_eq!(color.alpha_offset, None);
}
