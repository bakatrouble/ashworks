// SPDX-License-Identifier: LGPL-3.0-or-later
//! MorphShapeTween / MorphShapeSymbols /
//! EasingDetector tests.

use ffdec_swf::swf::Swf;
use ffdec_xfl::xfl::easing_detector::{
    frame_percent_to_ratio, get_ease_from_shape_ratios, ratio_to_frame_percent,
};
use ffdec_xfl::xfl::export::convert_swf;
use ffdec_xfl::xfl::{FlaVersion, XflExportSettings};

#[test]
fn easing_detector_pins() {
    assert_eq!(frame_percent_to_ratio(50.0, 0), 32767.5);
    assert_eq!(frame_percent_to_ratio(0.0, 80), 0.0);
    assert_eq!(frame_percent_to_ratio(100.0, -80), 65535.0);
    assert_eq!(ratio_to_frame_percent(0.0, 40), 0.0);
    assert_eq!(ratio_to_frame_percent(65535.0, 40), 100.0);
    assert_eq!(
        get_ease_from_shape_ratios(&mut vec![0, 21845, 43690, 65535]),
        Some(0)
    );
    assert_eq!(get_ease_from_shape_ratios(&mut Vec::new()), None);
}

fn tag_header(id: u16, len: usize) -> Vec<u8> {
    let code = (id << 6) | u16::try_from(len).unwrap_or(0);
    code.to_le_bytes().to_vec()
}

fn morph_payload(fills: usize) -> Vec<u8> {
    use ffdec_swf::tags::define_morph_shape_tag::DefineMorphShapeTag;
    use ffdec_swf::tags::resolved_tag::ResolvedTag;
    use ffdec_swf::types::fill_style::FillStyle;
    use ffdec_swf::types::morph_fill_style::MorphFillStyle;
    use ffdec_swf::types::morph_fill_style_array::MorphFillStyleArray;
    use ffdec_swf::types::morph_line_style_array::MorphLineStyleArray;
    use ffdec_swf::types::rect::Rect;
    use ffdec_swf::types::rgba::Rgba;
    use ffdec_swf::types::shape::Shape;
    use ffdec_swf::types::shaperecords::end_shape_record::EndShapeRecord;
    use ffdec_swf::types::shaperecords::shape_record::ShapeRecord;
    use ffdec_swf::types::shaperecords::straight_edge_record::StraightEdgeRecord;
    use ffdec_swf::types::shaperecords::style_change_record::StyleChangeRecord;

    let edges = |dx: i32, dy: i32| Shape {
        num_fill_bits: 1,
        num_line_bits: 0,
        shape_records: vec![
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
                delta_x: dx,
                delta_y: 0,
                ..StraightEdgeRecord::default()
            }),
            ShapeRecord::Straight(StraightEdgeRecord {
                num_bits: 8,
                general_line_flag: true,
                delta_x: 0,
                delta_y: dy,
                ..StraightEdgeRecord::default()
            }),
            ShapeRecord::Straight(StraightEdgeRecord {
                num_bits: 8,
                general_line_flag: true,
                delta_x: -dx,
                delta_y: -dy,
                ..StraightEdgeRecord::default()
            }),
            ShapeRecord::End(EndShapeRecord::default()),
        ],
    };
    let mut morph = DefineMorphShapeTag::new();
    morph.character_id = 15;
    morph.start_bounds = Rect::new(0, 400, 0, 400);
    morph.end_bounds = Rect::new(0, 800, 0, 800);
    morph.morph_fill_styles = MorphFillStyleArray {
        fill_styles: (0..fills)
            .map(|_| MorphFillStyle {
                fill_style_type: FillStyle::SOLID,
                start_color: Some(Rgba::new(255, 0, 0, 255)),
                end_color: Some(Rgba::new(0, 0, 255, 255)),
                ..MorphFillStyle::default()
            })
            .collect(),
    };
    morph.morph_line_styles = MorphLineStyleArray::V1(Vec::new());
    morph.start_edges = edges(200, 200);
    morph.end_edges = edges(400, 400);
    ResolvedTag::DefineMorphShape(morph)
        .get_data_bytes(10)
        .unwrap_or_else(|e| panic!("morph payload serializes: {e:?}"))
}

fn morph_swf(placements: &[(i32, i32)]) -> Vec<u8> {
    morph_swf_fills(placements, 1)
}

fn morph_swf_fills(placements: &[(i32, i32)], fills: usize) -> Vec<u8> {
    use ffdec_swf::tags::place_object2_tag::PlaceObject2Tag;
    use ffdec_swf::tags::resolved_tag::ResolvedTag;

    let mut body: Vec<u8> = Vec::new();
    let push = |body: &mut Vec<u8>, id: u16, payload: &[u8]| {
        body.extend(tag_header(id, payload.len()));
        body.extend_from_slice(payload);
    };
    push(&mut body, 69, &[0, 0, 0, 0]);
    push(&mut body, 46, &morph_payload(fills));
    let mut previous_depth: Option<i32> = None;
    for (depth, ratio) in placements {
        let mut place = PlaceObject2Tag::new();
        // Ratio changes on an occupied depth use move placements
        // (SWF morph authoring; builder carries state by move).
        place.place_flag_move = previous_depth == Some(*depth);
        previous_depth = Some(*depth);
        place.place_flag_has_character = !place.place_flag_move;
        place.place_flag_has_ratio = true;
        place.depth = *depth;
        place.character_id = 15;
        place.ratio = *ratio;
        let payload = ResolvedTag::PlaceObject2(place)
            .get_data_bytes(10)
            .unwrap_or_else(|e| panic!("placement serializes: {e:?}"));
        push(&mut body, 26, &payload);
        push(&mut body, 1, &[]);
    }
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

#[test]
fn morph_ratio_progression_recovers_shape_tween() {
    let bytes = morph_swf(&[(1, 0), (1, 16384), (1, 32768), (1, 49152), (1, 65535)]);
    let swf = Swf::from_bytes(&bytes).expect("morph SWF parses");
    let export = convert_swf(
        &swf,
        XflExportSettings::default(),
        FlaVersion::Mx2004,
        "probe",
    )
    .expect("conversion succeeds");
    let timeline = &export.document.timelines[0];
    let shape_frames: Vec<&ash_xfl::Frame> = timeline
        .layers
        .iter()
        .flat_map(|layer| &layer.frames)
        .filter(|frame| frame.tween_type.as_deref() == Some("shape"))
        .collect();
    assert_eq!(shape_frames.len(), 1, "timeline: {timeline:?}");
    let tween = shape_frames[0];
    assert_eq!(tween.duration, 4, "{tween:?}");
    assert_eq!(
        tween.raw_attrs.get("keyMode").map(String::as_str),
        Some("17922")
    );
    assert_eq!(
        tween.raw_attrs.get("acceleration").map(String::as_str),
        Some("0")
    );
    assert!(tween.has_morph_hints, "{tween:?}");
    assert_eq!(tween.morph_hints.len(), 3, "{tween:?}");
    assert_eq!(tween.morph_hints[0].key, "0");
    assert_eq!(tween.morph_hints[0].start_point, Some((0.0, 0.0)));
    assert_eq!(tween.morph_hints[0].end_point, Some((0.0, 0.0)));
    assert_eq!(tween.elements.len(), 1, "{tween:?}");
    assert!(tween.elements[0].shape.is_some(), "{tween:?}");
}

#[test]
fn short_morph_span_recovers_raw_shape_tween() {
    let bytes = morph_swf(&[(1, 0), (1, 65535)]);
    let swf = Swf::from_bytes(&bytes).expect("morph SWF parses");
    let export = convert_swf(
        &swf,
        XflExportSettings::default(),
        FlaVersion::Mx2004,
        "probe",
    )
    .expect("conversion succeeds");
    let timeline = &export.document.timelines[0];
    let shape_frames: Vec<&ash_xfl::Frame> = timeline
        .layers
        .iter()
        .flat_map(|layer| &layer.frames)
        .filter(|frame| frame.tween_type.as_deref() == Some("shape"))
        .collect();
    assert_eq!(shape_frames.len(), 1, "timeline: {timeline:?}");
    let tween = shape_frames[0];
    assert_eq!(tween.duration, 1, "{tween:?}");
    assert_eq!(
        tween.raw_attrs.get("acceleration").map(String::as_str),
        Some("0")
    );
    assert!(!tween.has_morph_hints, "{tween:?}");
    assert_eq!(tween.elements.len(), 1, "{tween:?}");
    assert!(tween.elements[0].shape.is_some(), "{tween:?}");
}

#[test]
fn reused_morph_becomes_wrapper_symbol() {
    let bytes = morph_swf(&[(1, 0), (1, 16384), (2, 0)]);
    let swf = Swf::from_bytes(&bytes).expect("morph SWF parses");
    let export = convert_swf(
        &swf,
        XflExportSettings::default(),
        FlaVersion::Mx2004,
        "probe",
    )
    .expect("conversion succeeds");
    let wrapper = export
        .symbols
        .iter()
        .find(|(name, symbol)| {
            name.contains("Symbol 15") && symbol.symbol_type == ash_xfl::SymbolType::MovieClip
        })
        .expect("reused morph wraps as a movie clip symbol");
    let timeline = wrapper.1.timeline.as_ref().expect("wrapper timeline");
    assert_eq!(timeline.layers.len(), 1, "{timeline:?}");
    assert_eq!(timeline.layers[0].frames.len(), 2, "{timeline:?}");
    // Placements stay symbol instances (no inline shape tween).
    let has_instance = export
        .document
        .timelines
        .iter()
        .flat_map(|t| &t.layers)
        .flat_map(|l| &l.frames)
        .flat_map(|f| &f.elements)
        .any(|e| e.kind == ash_xfl::ElementKind::SymbolInstance);
    assert!(has_instance, "document: {:?}", export.document.timelines);
    assert!(
        export
            .document
            .timelines
            .iter()
            .flat_map(|t| &t.layers)
            .flat_map(|l| &l.frames)
            .all(|f| f.tween_type.as_deref() != Some("shape")),
        "wrapped morphs do not shape-tween inline"
    );
}
