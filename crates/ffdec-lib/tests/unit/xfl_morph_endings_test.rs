// SPDX-License-Identifier: LGPL-3.0-or-later
//! MorphShapeEndings restore tests
//! (L511): a morph replaced by an
//! ordinary shape whose paints equal the
//! morph endpoint is rewritten to an
//! EndPlacement (ratio 65535) plus next-frame
//! display-list restore; differing geometry
//! leaves the timeline untouched.

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;
use ffdec_lib::flash::xfl::morph_shape_endings::restore;
use ffdec_lib::flash::xfl::morph_shape_symbols::MorphShapeSymbols;

fn tag_header(id: u16, len: usize) -> Vec<u8> {
    let code = (id << 6) | u16::try_from(len).unwrap_or(0);
    code.to_le_bytes().to_vec()
}

fn square_records(size: i32) -> Vec<ShapeRecord> {
    use ffdec_lib::flash::types::shaperecords::end_shape_record::EndShapeRecord;
    use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;
    use ffdec_lib::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
    use ffdec_lib::flash::types::shaperecords::style_change_record::StyleChangeRecord;

    vec![
        ShapeRecord::StyleChange(StyleChangeRecord {
            state_move_to: true,
            move_bits: 9,
            move_delta_x: 0,
            move_delta_y: 0,
            state_fill_style0: true,
            fill_style0: 1,
            ..StyleChangeRecord::default()
        }),
        ShapeRecord::Straight(StraightEdgeRecord {
            num_bits: 8,
            general_line_flag: true,
            delta_x: size,
            delta_y: 0,
            ..StraightEdgeRecord::default()
        }),
        ShapeRecord::Straight(StraightEdgeRecord {
            num_bits: 8,
            general_line_flag: true,
            delta_x: 0,
            delta_y: size,
            ..StraightEdgeRecord::default()
        }),
        ShapeRecord::Straight(StraightEdgeRecord {
            num_bits: 8,
            general_line_flag: true,
            delta_x: -size,
            delta_y: -size,
            ..StraightEdgeRecord::default()
        }),
        ShapeRecord::End(EndShapeRecord::default()),
    ]
}

fn morph_payload() -> Vec<u8> {
    use ffdec_lib::flash::tags::define_morph_shape_tag::DefineMorphShapeTag;
    use ffdec_lib::flash::types::fill_style::FillStyle;
    use ffdec_lib::flash::types::morph_fill_style::MorphFillStyle;
    use ffdec_lib::flash::types::morph_fill_style_array::MorphFillStyleArray;
    use ffdec_lib::flash::types::morph_line_style_array::MorphLineStyleArray;
    use ffdec_lib::flash::types::rect::Rect;
    use ffdec_lib::flash::types::rgba::Rgba;
    use ffdec_lib::flash::types::shape::Shape;

    let edges = |size: i32| Shape {
        num_fill_bits: 1,
        num_line_bits: 0,
        shape_records: square_records(size),
    };
    let mut morph = DefineMorphShapeTag::new();
    morph.character_id = 15;
    morph.start_bounds = Rect::new(0, 400, 0, 400);
    morph.end_bounds = Rect::new(0, 800, 0, 800);
    morph.morph_fill_styles = MorphFillStyleArray {
        fill_styles: vec![MorphFillStyle {
            fill_style_type: FillStyle::SOLID,
            start_color: Some(Rgba::new(255, 0, 0, 255)),
            end_color: Some(Rgba::new(0, 0, 255, 255)),
            ..MorphFillStyle::default()
        }],
    };
    morph.morph_line_styles = MorphLineStyleArray::V1(Vec::new());
    morph.start_edges = edges(200);
    morph.end_edges = edges(400);
    ResolvedTag::DefineMorphShape(morph)
        .get_data_bytes(10)
        .unwrap_or_else(|e| panic!("morph payload serializes: {e:?}"))
}

fn shape_payload(size: i32) -> Vec<u8> {
    use ffdec_lib::flash::tags::define_shape_tag::DefineShapeTag;
    use ffdec_lib::flash::types::fill_style::FillStyle;
    use ffdec_lib::flash::types::fill_style_array::FillStyleArray;
    use ffdec_lib::flash::types::line_style_array::LineStyleArray;
    use ffdec_lib::flash::types::rect::Rect;
    use ffdec_lib::flash::types::rgba::Rgba;
    use ffdec_lib::flash::types::shape_with_style::ShapeWithStyle;

    let mut shape = DefineShapeTag::new();
    shape.shape_id = 20;
    shape.shape_bounds = Rect::new(0, 800, 0, 800);
    shape.shapes = ShapeWithStyle {
        fill_styles: FillStyleArray {
            fill_styles: vec![FillStyle {
                fill_style_type: FillStyle::SOLID,
                color: Some(Rgba::new(0, 0, 255, 255)),
                ..FillStyle::default()
            }],
        },
        line_styles: LineStyleArray::V1(Vec::new()),
        num_fill_bits: 1,
        num_line_bits: 0,
        shape_records: square_records(size),
    };
    ResolvedTag::DefineShape(shape)
        .get_data_bytes(10)
        .unwrap_or_else(|e| panic!("shape payload serializes: {e:?}"))
}

fn place_payload(depth: i32, character_id: i32, ratio: Option<i32>) -> Vec<u8> {
    use ffdec_lib::flash::tags::place_object2_tag::PlaceObject2Tag;

    let mut place = PlaceObject2Tag::new();
    place.place_flag_has_character = true;
    place.depth = depth;
    place.character_id = character_id;
    if let Some(ratio) = ratio {
        place.place_flag_has_ratio = true;
        place.ratio = ratio;
    }
    ResolvedTag::PlaceObject2(place)
        .get_data_bytes(10)
        .unwrap_or_else(|e| panic!("placement serializes: {e:?}"))
}

fn remove_payload(depth: i32) -> Vec<u8> {
    use ffdec_lib::flash::tags::remove_object2_tag::RemoveObject2Tag;

    let mut remove = RemoveObject2Tag::new();
    remove.depth = depth;
    ResolvedTag::RemoveObject2(remove)
        .get_data_bytes(10)
        .unwrap_or_else(|e| panic!("remove serializes: {e:?}"))
}

/// SWF: morph 15 placed frame 1, removed and
/// replaced by ordinary shape 20 frame 2,
/// empty frame 3.
fn endings_swf(shape_size: i32) -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    let mut push = |id: u16, payload: &[u8]| {
        body.extend(tag_header(id, payload.len()));
        body.extend_from_slice(payload);
    };
    push(69, &[0, 0, 0, 0]);
    push(46, &morph_payload());
    push(2, &shape_payload(shape_size));
    push(26, &place_payload(5, 15, Some(0)));
    push(1, &[]);
    push(28, &remove_payload(5));
    push(26, &place_payload(5, 20, None));
    push(1, &[]);
    push(1, &[]);
    body.extend(tag_header(0, 0));
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend(b"FWS");
    bytes.push(10);
    let total = 8 + 2 + 2 + 2 + body.len();
    bytes.extend(u32::try_from(total).unwrap_or(0).to_le_bytes());
    bytes.extend([0x08, 0x00]);
    bytes.extend(0x1800_u16.to_le_bytes());
    bytes.extend(5_u16.to_le_bytes());
    bytes.extend(body);
    bytes
}

fn summarize(tags: &[ResolvedTag]) -> Vec<String> {
    let mut out = Vec::new();
    for tag in tags {
        match tag {
            ResolvedTag::PlaceObject2(po) => out.push(format!(
                "PO2 d{} c{} r{}",
                po.depth,
                po.character_id,
                if po.place_flag_has_ratio {
                    po.ratio
                } else {
                    -1
                }
            )),
            ResolvedTag::RemoveObject2(rm) => out.push(format!("RM2 d{}", rm.depth)),
            ResolvedTag::ShowFrame(_) => out.push("SF".to_string()),
            _ => {}
        }
    }
    out
}

#[test]
fn endpoint_shape_is_restored_to_morph_ending() {
    let swf = Swf::from_bytes(&endings_swf(400)).expect("fixture SWF parses");
    let restored = restore(&swf, &swf.tags, &MorphShapeSymbols::default());
    let summary = summarize(&restored);
    assert_eq!(
        summary,
        vec![
            "PO2 d5 c15 r0",
            "SF",
            "RM2 d5",
            "PO2 d5 c15 r65535",
            "SF",
            "RM2 d5",
            "PO2 d5 c20 r-1",
            "SF",
        ],
        "endpoint placement replaces compiled shape, display list restored next frame: {summary:?}"
    );
}

#[test]
fn differing_geometry_is_left_untouched() {
    let swf = Swf::from_bytes(&endings_swf(300)).expect("fixture SWF parses");
    let restored = restore(&swf, &swf.tags, &MorphShapeSymbols::default());
    let summary = summarize(&restored);
    assert_eq!(
        summary,
        vec![
            "PO2 d5 c15 r0",
            "SF",
            "RM2 d5",
            "PO2 d5 c20 r-1",
            "SF",
            "SF",
        ],
        "non-matching shape passes through unchanged: {summary:?}"
    );
}
