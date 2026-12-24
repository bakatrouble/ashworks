//! DOMShape merge tests: shapes active in one frame
//! publish as one merged `DefineShape` at the last shape's depth.

use super::xfl::{
    frame_with, instance_element, layer_with, rect_interior, shape_element, symbol_with,
    timeline_with,
};
use super::xfl_span::placements_of;
use ash_xfl::Matrix2d;

pub(super) fn plain_rect(hex: &str) -> ash_xfl::ShapeInterior {
    let mut interior = rect_interior();
    interior.matrix = None;
    interior.strokes.clear();
    interior.edges[0].stroke_style = 0;
    interior.fills[0].fill = super::xfl::solid(hex);
    interior
}

pub(super) fn defined_shapes(lowerer: &ash_xfl_compile::Lowerer<'_>) -> Vec<swf::Shape> {
    lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineShape(shape) => Some((**shape).clone()),
            _ => None,
        })
        .collect()
}

fn color(hex: (u8, u8, u8)) -> swf::FillStyle {
    swf::FillStyle::Color(swf::Color {
        r: hex.0,
        g: hex.1,
        b: hex.2,
        a: 255,
    })
}

#[test]
fn two_shapes_one_frame_merge_at_last_depth() {
    // Slice J (thumbIcon pin): two shapes in one frame publish as
    // one DefineShape at the last shape's depth, later shapes
    // behind a new-styles marker at move (0,0), slots reset to 0.
    let symbol = symbol_with(
        "MergeLike",
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(
                vec![
                    shape_element(plain_rect("#000000")),
                    shape_element(plain_rect("#00FF00")),
                ],
                0,
                None,
            )],
        )]),
    );
    let symbols = vec![symbol];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[0]).expect("sprite");
    assert_eq!(placements_of(&lowerer, id), [(2, 0, false)]);
    let shapes = defined_shapes(&lowerer);
    assert_eq!(shapes.len(), 1);
    let merged = &shapes[0];
    assert_eq!(merged.version, 2);
    assert_eq!(merged.styles.fill_styles, vec![color((0, 0, 0))]);
    assert_eq!(merged.shape.len(), 11);
    let markers: Vec<&swf::StyleChangeData> = merged
        .shape
        .iter()
        .filter_map(|rec| match rec {
            swf::ShapeRecord::StyleChange(sc) if sc.new_styles.is_some() => Some(&**sc),
            _ => None,
        })
        .collect();
    assert_eq!(markers.len(), 1);
    let marker = markers[0];
    assert_eq!(marker.move_to.map(|p| (p.x.get(), p.y.get())), Some((0, 0)));
    assert_eq!(marker.fill_style_0, Some(0));
    assert_eq!(marker.fill_style_1, Some(0));
    assert_eq!(marker.line_style, Some(0));
    assert_eq!(
        marker.new_styles.as_ref().expect("styles").fill_styles,
        vec![color((0, 255, 0))]
    );
}

#[test]
fn merged_records_follow_bottom_up_layer_order() {
    // Slice J (Finishes pin): doc order is top layer first; the
    // bottom shape's records/styles lead the merged shape.
    let top = layer_with(
        "Top",
        ash_xfl::LayerType::Normal,
        vec![frame_with(
            vec![shape_element(plain_rect("#00FF00"))],
            0,
            None,
        )],
    );
    let bottom = layer_with(
        "Bottom",
        ash_xfl::LayerType::Normal,
        vec![frame_with(
            vec![shape_element(plain_rect("#000000"))],
            0,
            None,
        )],
    );
    let symbol = symbol_with("Layered", timeline_with(vec![top, bottom]));
    let symbols = vec![symbol];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[0]).expect("sprite");
    assert_eq!(placements_of(&lowerer, id), [(2, 0, false)]);
    let shapes = defined_shapes(&lowerer);
    assert_eq!(shapes.len(), 1);
    assert_eq!(shapes[0].styles.fill_styles, vec![color((0, 0, 0))]);
}

#[test]
fn filtered_shape_blocks_merge() {
    // A shape carrying filters keeps its own placement (PO3);
    // merging never drops a filter list onto the shared char.
    let mut filtered = shape_element(plain_rect("#000000"));
    filtered.filters = vec![ash_xfl::FilterEntry {
        kind: ash_xfl::FilterKind::DropShadow(ash_xfl::DropShadowData {
            blur_x: Some(3.0),
            blur_y: Some(3.0),
            strength: Some(1.15),
            quality: Some(3.0),
            ..ash_xfl::DropShadowData::default()
        }),
        raw_attrs: std::collections::BTreeMap::new(),
    }];
    let symbol = symbol_with(
        "Filtered",
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(
                vec![filtered, shape_element(plain_rect("#00FF00"))],
                0,
                None,
            )],
        )]),
    );
    let symbols = vec![symbol];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[0]).expect("sprite");
    assert_eq!(placements_of(&lowerer, id), [(1, 0, true), (2, 0, false)]);
    assert_eq!(defined_shapes(&lowerer).len(), 2);
}

pub(super) fn sprite_places(
    lowerer: &ash_xfl_compile::Lowerer<'_>,
    sprite_id: u16,
) -> Vec<(u16, u8, Option<swf::BlendMode>)> {
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
            _ => None,
        })
        .expect("sprite");
    sprite
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::PlaceObject(p) => Some((p.depth, p.version, p.blend_mode)),
            _ => None,
        })
        .collect()
}

#[test]
fn blended_shape_places_po3_and_blocks_merge() {
    // A blended shape keeps its own placement carrying the PO3
    // blend byte; it never merges into the frame's shared char
    // (a merged placement composites once, per-shape blends
    // must composite per shape). Mirrors filtered_shape_blocks_merge.
    let mut blended = shape_element(plain_rect("#000000"));
    blended
        .raw_attrs
        .insert("blendMode".to_string(), "screen".to_string());
    let symbol = symbol_with(
        "Blended",
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(
                vec![blended, shape_element(plain_rect("#00FF00"))],
                0,
                None,
            )],
        )]),
    );
    let symbols = vec![symbol];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[0]).expect("sprite");
    assert_eq!(
        sprite_places(&lowerer, id),
        [(1, 3, Some(swf::BlendMode::Screen)), (2, 2, None),]
    );
    assert_eq!(defined_shapes(&lowerer).len(), 2);
}

#[test]
fn single_blended_shape_places_po3() {
    let mut blended = shape_element(plain_rect("#000000"));
    blended
        .raw_attrs
        .insert("blendMode".to_string(), "multiply".to_string());
    let symbol = symbol_with(
        "SoloBlend",
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(vec![blended], 0, None)],
        )]),
    );
    let symbols = vec![symbol];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[0]).expect("sprite");
    assert_eq!(
        sprite_places(&lowerer, id),
        [(1, 3, Some(swf::BlendMode::Multiply))]
    );
}

#[test]
fn breath_boundary_segments_at_new_threshold() {
    // Slice K re-fit (unrounded perp, T=3.63): breathSymbol
    // segment perp_u 3.62 paired-Line straightens; perp 3.80
    // paired-Quad stays curved.
    let mut interior = rect_interior();
    interior.matrix = None;
    interior.edges[0].segments = vec![
        ash_xfl::EdgeSegment::MoveTo(-58.0, 47.0),
        ash_xfl::EdgeSegment::CurveTo(-49.2, 43.1, -33.0, 46.0),
    ];
    let shape = ash_xfl_compile::lower_shape(&interior).expect("lowered");
    assert!(matches!(
        shape.shape[1],
        swf::ShapeRecord::StraightEdge { .. }
    ));
    interior.edges[0].segments = vec![
        ash_xfl::EdgeSegment::MoveTo(12.0, -24.0),
        ash_xfl::EdgeSegment::CurveTo(5.0, -9.0, -3.0, -5.0),
    ];
    let shape = ash_xfl_compile::lower_shape(&interior).expect("lowered");
    assert!(matches!(
        shape.shape[1],
        swf::ShapeRecord::CurvedEdge { .. }
    ));
}

pub(super) fn clip_placements(
    lowerer: &ash_xfl_compile::Lowerer<'_>,
    sprite_id: u16,
) -> Vec<(u16, Option<u16>)> {
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(sprite) if sprite.id == sprite_id => Some(sprite),
            _ => None,
        })
        .expect("sprite tag");
    sprite
        .tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::PlaceObject(place) => Some((place.depth, place.clip_depth)),
            _ => None,
        })
        .collect()
}

pub(super) fn masked_layer(
    name: &str,
    parent: i32,
    element: ash_xfl::TimelineElement,
) -> ash_xfl::Layer {
    let mut layer = layer_with(
        name,
        ash_xfl::LayerType::Normal,
        vec![frame_with(vec![element], 0, None)],
    );
    layer.parent_layer_index = Some(parent);
    layer
}

#[test]
fn mask_depths_and_clip_match_paired_pattern() {
    // Slice M pins (Breast Belly large): mask at depth 1 with
    // clip 4, masked instance at depth 2, outline at depth 5.
    let inner = symbol_with(
        "Inner",
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(
                vec![shape_element(plain_rect("#FF0000"))],
                0,
                None,
            )],
        )]),
    );
    let outline = layer_with(
        "Outline",
        ash_xfl::LayerType::Normal,
        vec![frame_with(
            vec![shape_element(plain_rect("#000000"))],
            0,
            None,
        )],
    );
    let mask = layer_with(
        "Mask",
        ash_xfl::LayerType::Mask,
        vec![frame_with(
            vec![shape_element(plain_rect("#00FF00"))],
            0,
            None,
        )],
    );
    let fill = masked_layer("Fill", 1, instance_element("Inner", Matrix2d::default()));
    let outer = symbol_with("Outer", timeline_with(vec![outline, mask, fill]));
    let symbols = vec![inner, outer];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[1]).expect("sprite");
    assert_eq!(
        clip_placements(&lowerer, id),
        vec![(1, Some(4)), (2, None), (5, None)]
    );
    // Mask and outline shapes stay separate (never merge).
    assert_eq!(defined_shapes(&lowerer).len(), 3);
}

#[test]
fn two_masked_layers_stride_two_depths() {
    // Slice M pins (Breast Chest): mask 1/clip 6, masked at
    // depths 2 and 4, outline at 7.
    let inner = symbol_with(
        "Inner",
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(
                vec![shape_element(plain_rect("#FF0000"))],
                0,
                None,
            )],
        )]),
    );
    let outline = layer_with(
        "Outline",
        ash_xfl::LayerType::Normal,
        vec![frame_with(
            vec![shape_element(plain_rect("#000000"))],
            0,
            None,
        )],
    );
    let mask = layer_with(
        "Mask",
        ash_xfl::LayerType::Mask,
        vec![frame_with(
            vec![shape_element(plain_rect("#00FF00"))],
            0,
            None,
        )],
    );
    let tan = masked_layer("Tan", 1, instance_element("Inner", Matrix2d::default()));
    let skin = masked_layer("Skin", 1, instance_element("Inner", Matrix2d::default()));
    let outer = symbol_with("Outer", timeline_with(vec![outline, mask, tan, skin]));
    let symbols = vec![inner, outer];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[1]).expect("sprite");
    assert_eq!(
        clip_placements(&lowerer, id),
        vec![(1, Some(6)), (2, None), (4, None), (7, None)]
    );
}
