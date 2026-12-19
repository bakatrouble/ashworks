//! Span padding / frame-label tests (slice F): empty leading
//! and trailing frames emit one ShowFrame each (frameCount is
//! the padded total, no removes for never-placed depths), and
//! frame labels emit after removes, before placements.

use super::xfl::{
    frame_with, instance_element, layer_with, rect_interior, shape_element, symbol_with,
    timeline_with,
};
use flex_xfl::Matrix2d;

fn labeled(mut frame: flex_xfl::Frame, name: &str) -> flex_xfl::Frame {
    frame.label = Some(name.to_string());
    frame
}

fn inner_symbol() -> flex_xfl::SymbolItem {
    symbol_with(
        "Inner",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
        )]),
    )
}

fn tan_fill_like(labels: bool) -> flex_xfl::SymbolItem {
    let inst = || instance_element("Inner", Matrix2d::default());
    let wrap = |frame: flex_xfl::Frame, name: &str| {
        if labels { labeled(frame, name) } else { frame }
    };
    symbol_with(
        "TanLike",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![
                wrap(frame_with(vec![], 0, None), "None"),
                wrap(frame_with(vec![inst()], 1, None), "Full"),
                wrap(frame_with(vec![inst()], 2, None), "Bikini"),
                wrap(frame_with(vec![], 3, None), "Swimsuit"),
                wrap(frame_with(vec![], 4, None), "Swimsuit-T"),
            ],
        )]),
    )
}

fn sprite_tokens(lowerer: &flex_xfl_compile::Lowerer<'_>, sprite_id: u16) -> Vec<String> {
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
        .map(|tag| match tag {
            swf::Tag::ShowFrame => "SF".to_string(),
            swf::Tag::FrameLabel(label) => {
                format!("FL({})", label.label.to_str_lossy(swf::UTF_8))
            }
            swf::Tag::PlaceObject(place) => {
                let act = match place.action {
                    swf::PlaceObjectAction::Place(c) => format!("Place({c})"),
                    swf::PlaceObjectAction::Replace(c) => format!("Replace({c})"),
                    swf::PlaceObjectAction::Modify => "Modify".to_string(),
                    swf::PlaceObjectAction::None => "None".to_string(),
                };
                format!("{act}@{}", place.depth)
            }
            swf::Tag::RemoveObject(remove) => format!("Remove@{}", remove.depth),
            swf::Tag::End => "End".to_string(),
            _ => "Other".to_string(),
        })
        .collect()
}

#[test]
fn empty_edge_frames_pad_showframes_and_framecount() {
    // Tan Fill shape without labels: SF per empty frame, removal
    // only when the element actually disappears, frameCount=5.
    let symbols = vec![inner_symbol(), tan_fill_like(false)];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[1]).expect("sprite");
    let tokens = sprite_tokens(&lowerer, id);
    assert_eq!(tokens[0], "SF");
    assert!(tokens[1].starts_with("Place("), "{tokens:?}");
    assert_eq!(&tokens[2..], ["SF", "SF", "Remove@1", "SF", "SF"]);
    let frames = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(sprite) if sprite.id == id => Some(sprite.num_frames),
            _ => None,
        })
        .expect("sprite");
    assert_eq!(frames, 5);
}

#[test]
fn frame_labels_emit_after_removes_before_placements() {
    let symbols = vec![inner_symbol(), tan_fill_like(true)];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[1]).expect("sprite");
    let tokens = sprite_tokens(&lowerer, id);
    assert_eq!(tokens[0], "FL(None)");
    assert_eq!(tokens[1], "SF");
    assert_eq!(tokens[2], "FL(Full)");
    assert!(tokens[3].starts_with("Place("), "{tokens:?}");
    assert_eq!(tokens[4], "SF");
    assert_eq!(tokens[5], "FL(Bikini)");
    assert_eq!(tokens[6], "SF");
    assert_eq!(tokens[7], "Remove@1");
    assert_eq!(tokens[8], "FL(Swimsuit)");
    assert_eq!(tokens[9], "SF");
    assert_eq!(tokens[10], "FL(Swimsuit-T)");
    assert_eq!(tokens[11], "SF");
}

#[test]
fn all_empty_symbol_pads_every_frame() {
    let symbol = symbol_with(
        "Empty",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![
                frame_with(vec![], 0, None),
                frame_with(vec![], 1, None),
                frame_with(vec![], 2, None),
            ],
        )]),
    );
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[0]).expect("sprite");
    assert_eq!(sprite_tokens(&lowerer, id), ["SF", "SF", "SF"]);
}

fn group_element(
    matrix: Option<Matrix2d>,
    members: Vec<flex_xfl::TimelineElement>,
) -> flex_xfl::TimelineElement {
    let mut element = shape_element(flex_xfl::ShapeInterior::default());
    element.kind = flex_xfl::ElementKind::Group;
    element.shape = None;
    element.matrix = matrix;
    element.members = members;
    element
}

pub(super) fn placements_of(
    lowerer: &flex_xfl_compile::Lowerer<'_>,
    sprite_id: u16,
) -> Vec<(u16, i32, bool)> {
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
            swf::Tag::PlaceObject(place) => Some((
                place.depth,
                place.matrix.map_or(0, |m| m.tx.get()),
                place.filters.is_some(),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn group_matrix_is_dropped_and_consumes_no_depth() {
    // VigourCounter pin: group tx=35.4px is NOT applied; members
    // place at their own matrices (26.7px -> 534 twips) at
    // depths 1 and 2.
    let inner = inner_symbol();
    let first = instance_element(
        "Inner",
        Matrix2d {
            tx: 26.7,
            ty: -8.35,
            ..Matrix2d::default()
        },
    );
    let second = instance_element(
        "Inner",
        Matrix2d {
            tx: 7.6,
            ..Matrix2d::default()
        },
    );
    let grouped = group_element(
        Some(Matrix2d {
            tx: 35.4,
            ..Matrix2d::default()
        }),
        vec![first, second],
    );
    let outer = symbol_with(
        "Outer",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![grouped], 0, None)],
        )]),
    );
    let symbols = vec![inner, outer];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[1]).expect("sprite");
    assert_eq!(
        placements_of(&lowerer, id),
        [(1, 534, false), (2, 152, false)]
    );
}

#[test]
fn nested_groups_flatten_depths() {
    let inner = inner_symbol();
    let inst = |tx: f64| {
        instance_element(
            "Inner",
            Matrix2d {
                tx,
                ..Matrix2d::default()
            },
        )
    };
    let grouped = group_element(
        Some(Matrix2d {
            tx: 10.0,
            ..Matrix2d::default()
        }),
        vec![group_element(None, vec![inst(1.0)]), inst(2.0)],
    );
    let outer = symbol_with(
        "Outer",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![grouped], 0, None)],
        )]),
    );
    let symbols = vec![inner, outer];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[1]).expect("sprite");
    assert_eq!(
        placements_of(&lowerer, id),
        [(1, 20, false), (2, 40, false)]
    );
}

#[test]
fn group_carrying_filters_gates() {
    let inner = inner_symbol();
    let mut grouped = group_element(None, vec![instance_element("Inner", Matrix2d::default())]);
    grouped.filters = vec![flex_xfl::FilterEntry {
        kind: flex_xfl::FilterKind::DropShadow(flex_xfl::DropShadowData {
            blur_x: Some(3.0),
            blur_y: Some(3.0),
            strength: Some(1.15),
            quality: Some(3.0),
            ..flex_xfl::DropShadowData::default()
        }),
        raw_attrs: std::collections::BTreeMap::new(),
    }];
    let outer = symbol_with(
        "Outer",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![grouped], 0, None)],
        )]),
    );
    let symbols = vec![inner, outer];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[1]).is_none());
}

#[test]
fn group_carrying_blend_mode_gates() {
    // A group has no placement of its own (members place at
    // their own depths), so a group-level blendMode has no
    // sound single placement and gates, like group filters.
    let inner = inner_symbol();
    let mut grouped = group_element(None, vec![instance_element("Inner", Matrix2d::default())]);
    grouped
        .raw_attrs
        .insert("blendMode".to_string(), "add".to_string());
    let outer = symbol_with(
        "Outer",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![grouped], 0, None)],
        )]),
    );
    let symbols = vec![inner, outer];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[1]).is_none());
}

#[test]
fn group_carrying_cache_as_bitmap_gates() {
    // A group has no placement of its own, so a group-level
    // cacheAsBitmap gates (same disposition as group
    // blend/filters).
    let inner = inner_symbol();
    let mut grouped = group_element(None, vec![instance_element("Inner", Matrix2d::default())]);
    grouped
        .raw_attrs
        .insert("cacheAsBitmap".to_string(), "true".to_string());
    let outer = symbol_with(
        "Outer",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![grouped], 0, None)],
        )]),
    );
    let symbols = vec![inner, outer];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[1]).is_none());
}

#[test]
fn conflicting_labels_at_same_index_gate() {
    let layer_a = layer_with(
        "A",
        flex_xfl::LayerType::Normal,
        vec![labeled(frame_with(vec![], 0, None), "one")],
    );
    let layer_b = layer_with(
        "B",
        flex_xfl::LayerType::Normal,
        vec![labeled(frame_with(vec![], 0, None), "two")],
    );
    let symbol = symbol_with("Conflict", timeline_with(vec![layer_a, layer_b]));
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
}
