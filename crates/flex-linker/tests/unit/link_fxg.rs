//! FXG asset tag layout (public API only).
//!
//! Reference layout of a transcoded FXG view (`cm-v-fxg-00`): one
//! `DefineShape4` per shape with the style arrays in the `ShapeWithStyle`
//! header, then one `DefineSprite` with no frames holding the placements.

use flex_linker::{emit_asset_tags, prepare_assets, AssetKind, EmbedAsset};

const VIEW_X0: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><Rect x=\"10\" y=\"10\" width=\"50\" height=\"50\"><fill><SolidColor color=\"#FF0000\" alpha=\"0.8\"/></fill></Rect></Graphic>";

#[test]
fn fxg_view_emits_define_shape4_then_frameless_sprite() {
    let assets = vec![EmbedAsset::new(
        "fxg.views.x0",
        AssetKind::Fxg,
        VIEW_X0.as_bytes().to_vec(),
    )];
    let (prepared, font_names) = prepare_assets(&assets).expect("prepare fxg");
    let (mut tags, mut bindings, mut exports) = (Vec::new(), Vec::new(), Vec::new());
    let (mut grids, mut licenses, mut next_id) = (Vec::new(), Vec::new(), 1u16);
    emit_asset_tags(
        &prepared,
        &assets,
        &font_names,
        &mut tags,
        &mut bindings,
        &mut exports,
        &mut grids,
        &mut licenses,
        &mut next_id,
    )
    .expect("emit fxg");
    assert_eq!(tags.len(), 2, "one shape plus one sprite");
    match &tags[0] {
        swf::Tag::DefineShape(shape) => assert_eq!(shape.version, 4),
        other => panic!("first tag must be DefineShape4, got {other:?}"),
    }
    match &tags[1] {
        swf::Tag::DefineSprite(sprite) => {
            assert_eq!(sprite.num_frames, 0, "view sprite has no frames");
            assert_eq!(sprite.tags.len(), 1, "one PlaceObject per shape");
        }
        other => panic!("second tag must be DefineSprite, got {other:?}"),
    }
}

#[test]
fn fxg_group_view_emits_shapes_group_sprite_then_root() {
    // `cm-v-fxg-04` reference order: DefineShape4, DefineShape4, the group
    // DefineSprite (two placements), then the view DefineSprite (one
    // placement of the group).
    const GROUP_VIEW: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><Group><Rect x=\"5\" y=\"55\" width=\"20\" height=\"20\"><fill><SolidColor color=\"#123456\"/></fill></Rect><Ellipse x=\"30\" y=\"55\" width=\"20\" height=\"20\"><fill><SolidColor color=\"#654321\"/></fill></Ellipse></Group></Graphic>";
    let assets = vec![EmbedAsset::new(
        "fxg.views.x4",
        AssetKind::Fxg,
        GROUP_VIEW.as_bytes().to_vec(),
    )];
    let (prepared, font_names) = prepare_assets(&assets).expect("prepare fxg");
    let (mut tags, mut bindings, mut exports) = (Vec::new(), Vec::new(), Vec::new());
    let (mut grids, mut licenses, mut next_id) = (Vec::new(), Vec::new(), 1u16);
    emit_asset_tags(
        &prepared,
        &assets,
        &font_names,
        &mut tags,
        &mut bindings,
        &mut exports,
        &mut grids,
        &mut licenses,
        &mut next_id,
    )
    .expect("emit fxg");
    let names: Vec<&str> = tags
        .iter()
        .map(|tag| match tag {
            swf::Tag::DefineShape(_) => "DefineShape",
            swf::Tag::DefineSprite(_) => "DefineSprite",
            _ => "other",
        })
        .collect();
    assert_eq!(
        names,
        ["DefineShape", "DefineShape", "DefineSprite", "DefineSprite"]
    );
    match &tags[2] {
        swf::Tag::DefineSprite(group) => assert_eq!(group.tags.len(), 2),
        other => panic!("group sprite expected, got {other:?}"),
    }
    match &tags[3] {
        swf::Tag::DefineSprite(root) => assert_eq!(root.tags.len(), 1),
        other => panic!("root sprite expected, got {other:?}"),
    }
}
