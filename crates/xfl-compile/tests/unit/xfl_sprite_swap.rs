//! Sprite-character swap lowering: players ignore a Move
//! (Replace) placement that swaps in a sprite character
//! (the existing child instance is kept across goto replay
//! and sequential playback), so a character change involving
//! a sprite lowers to Remove + fresh Place instead.

use super::xfl::{
    frame_with, instance_element, layer_with, rect_interior, shape_element, symbol_with,
    timeline_with,
};
use ash_xfl::Matrix2d;

fn sprite_tokens(lowerer: &ash_xfl_compile::Lowerer<'_>, sprite_id: u16) -> Vec<String> {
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

fn inner(name: &str) -> ash_xfl::SymbolItem {
    // Genuine sprite (MovieClip) symbols: single-shape graphics
    // flatten to shape characters and no longer swap as sprites.
    let mut symbol = symbol_with(
        name,
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
        )]),
    );
    symbol.symbol_type = ash_xfl::SymbolType::MovieClip;
    symbol
}

#[test]
fn sprite_character_swap_emits_remove_and_place() {
    let outer = symbol_with(
        "Outer",
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![
                frame_with(
                    vec![instance_element("InnerA", Matrix2d::default())],
                    0,
                    None,
                ),
                frame_with(
                    vec![instance_element("InnerB", Matrix2d::default())],
                    1,
                    None,
                ),
            ],
        )]),
    );
    let symbols = vec![inner("InnerA"), inner("InnerB"), outer];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[2]).expect("sprite");
    let tokens = sprite_tokens(&lowerer, id);
    assert!(
        tokens[0].starts_with("Place("),
        "first frame places: {tokens:?}"
    );
    assert_eq!(tokens[1], "SF");
    assert_eq!(tokens[2], "Remove@1", "swap removes first: {tokens:?}");
    assert!(
        tokens[3].starts_with("Place("),
        "swap places fresh: {tokens:?}"
    );
    assert_eq!(tokens[4], "SF");
    assert!(
        !tokens.iter().any(|t| t.starts_with("Replace(")),
        "no Replace for sprite swap: {tokens:?}"
    );
}
