// SPDX-License-Identifier: LGPL-3.0-or-later
//! Mask-span depth coverage in SWF -> XFL export
//! (Java `depthToFrames.clear`,
//! `XFLConverter.java:5373-5403`): depths inside a
//! mask span (the mask depth itself included, the
//! clip depth excluded) are emitted once as
//! mask/masked layers; their ordinary layers keep
//! only the frames outside the span.

use ash_xfl::{FillKind, LayerType};
use ffdec_swf::swf::Swf;
use ffdec_swf::tags::resolved_tag::ResolvedTag;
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

/// Writer-built solid-triangle DefineShape payload
/// (mirrors `xfl_export_test::define_shape_payload`).
fn define_shape_payload(shape_id: i32, red: i32, green: i32, blue: i32) -> Vec<u8> {
    use ffdec_swf::tags::define_shape_tag::DefineShapeTag;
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

    let mut shape = DefineShapeTag::new();
    shape.shape_id = shape_id;
    shape.shape_bounds = Rect::new(0, 200, 0, 200);
    shape.shapes = ShapeWithStyle {
        fill_styles: FillStyleArray {
            fill_styles: vec![FillStyle {
                fill_style_type: FillStyle::SOLID,
                color: Some(Rgba::new(red, green, blue, 255)),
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

/// PlaceObject2 payload: flags byte, depth, character,
/// then clip depth when the clip-depth flag (0x40) set.
fn place_object2(depth: u16, character_id: u16, clip_depth: Option<u16>) -> Vec<u8> {
    place_object2_flags(depth, character_id, clip_depth, false)
}

fn place_object2_flags(
    depth: u16,
    character_id: u16,
    clip_depth: Option<u16>,
    flag_move: bool,
) -> Vec<u8> {
    let mut flags = 0x02_u8;
    if clip_depth.is_some() {
        flags |= 0x40;
    }
    if flag_move {
        flags |= 0x01;
    }
    let mut payload = vec![flags];
    payload.extend(depth.to_le_bytes());
    payload.extend(character_id.to_le_bytes());
    if let Some(clip) = clip_depth {
        payload.extend(clip.to_le_bytes());
    }
    payload
}

const RED: &str = "#FF0000";
const GREEN: &str = "#00FF00";
const BLUE: &str = "#0000FF";
/// The mask shape (character 10) converts as a
/// graphic-symbol instance, not inline shape fills.
const MASK_REF: &str = "Graphics/Symbol 10";

fn is_mask_marker(color: &str) -> bool {
    color == RED || color == MASK_REF
}

fn frame_fill_colors(frames: &[ash_xfl::Frame]) -> Vec<(usize, u32, String)> {
    let mut out = Vec::new();
    for frame in frames {
        for element in &frame.elements {
            let mut pushed_fill = false;
            if let Some(shape) = element.shape.as_deref() {
                for fill in &shape.fills {
                    if let FillKind::Solid {
                        color: Some(color), ..
                    } = &fill.fill
                    {
                        out.push((frame.index, frame.duration, color.clone()));
                        pushed_fill = true;
                    }
                }
            }
            if !pushed_fill && let Some(lib) = &element.library_item_ref {
                out.push((frame.index, frame.duration, lib.clone()));
            }
        }
    }
    out
}

#[test]
fn mask_span_depths_emit_once_and_trim_ordinary_frames() {
    let mask_shape = define_shape_payload(10, 255, 0, 0);
    let masked_shape = define_shape_payload(11, 0, 255, 0);
    let boundary_shape = define_shape_payload(12, 0, 0, 255);
    // Depth 1 (red) masks depth 2 (green) up to clip
    // depth 3 (blue) on frames 0-1; frame 2 ends the
    // span with a move placement carrying
    // clip_depth == depth (a non-move re-place over
    // an occupied depth does not apply).
    let mask_place = place_object2(1, 10, Some(3));
    let masked_place = place_object2(2, 11, None);
    let boundary_place = place_object2(3, 12, None);
    let unclipped_place = place_object2_flags(1, 10, Some(1), true);
    let show_frame: &[u8] = &[];
    let bytes = swf_with_tags(&[
        (69, FILE_ATTRIBUTES),
        (2, &mask_shape),
        (2, &masked_shape),
        (2, &boundary_shape),
        (26, &mask_place),
        (26, &masked_place),
        (26, &boundary_place),
        (1, show_frame),
        (1, show_frame),
        (26, &unclipped_place),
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
    let layers_of = |kind: LayerType| {
        timeline
            .layers
            .iter()
            .filter(|layer| layer.layer_type == kind)
            .collect::<Vec<_>>()
    };

    let mask_colors: Vec<_> = layers_of(LayerType::Mask)
        .iter()
        .flat_map(|layer| frame_fill_colors(&layer.frames))
        .collect();
    assert!(
        mask_colors.iter().any(|(_, _, c)| is_mask_marker(c)),
        "mask layer holds the mask shape: {mask_colors:?}"
    );

    let masked_colors: Vec<_> = layers_of(LayerType::Masked)
        .iter()
        .flat_map(|layer| frame_fill_colors(&layer.frames))
        .collect();
    assert!(
        masked_colors.iter().any(|(i, _, c)| c == GREEN && *i == 0),
        "masked layer holds the masked shape at frame 0: {masked_colors:?}"
    );
    assert!(
        !masked_colors.iter().any(|(i, _, c)| c == GREEN && *i >= 2),
        "masked layer stops at the span end: {masked_colors:?}"
    );

    let normal_colors: Vec<_> = layers_of(LayerType::Normal)
        .iter()
        .flat_map(|layer| frame_fill_colors(&layer.frames))
        .collect();
    // Regression: the mask/masked shapes must not be
    // duplicated as ordinary layers inside the span.
    assert!(
        !normal_colors
            .iter()
            .any(|(i, _, c)| *i < 2 && (is_mask_marker(c) || c == GREEN)),
        "no ordinary duplicate inside the mask span: {normal_colors:?}"
    );
    // Outside the span the persisted depths return as
    // ordinary content (trimmed continuation pieces).
    assert!(
        normal_colors.iter().any(|(i, _, c)| *i >= 2 && c == GREEN),
        "masked depth persists as ordinary after the span: {normal_colors:?}"
    );
    assert!(
        normal_colors
            .iter()
            .any(|(i, _, c)| *i >= 2 && is_mask_marker(c)),
        "mask depth persists as ordinary after the span: {normal_colors:?}"
    );
    // The clip-depth boundary depth is not covered.
    assert!(
        normal_colors.iter().any(|(i, _, c)| *i == 0 && c == BLUE),
        "clip-depth boundary stays ordinary at frame 0: {normal_colors:?}"
    );
}
