//! FXG asset tag layout (public API only).
//!
//! Reference layout of a transcoded FXG view (`cm-v-fxg-00`): one
//! `DefineShape4` per shape with the style arrays in the `ShapeWithStyle`
//! header, then one `DefineSprite` with no frames holding the placements.

use flex_linker::{AssetKind, EmbedAsset, emit_asset_tags, prepare_assets};

const VIEW_X0: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><Rect x=\"10\" y=\"10\" width=\"50\" height=\"50\"><fill><SolidColor color=\"#FF0000\" alpha=\"0.8\"/></fill></Rect></Graphic>";

#[test]
fn fxg_view_emits_define_shape4_then_frameless_sprite() {
    let assets = vec![EmbedAsset::new(
        "fxg.views.x0",
        AssetKind::Fxg { images: Vec::new() },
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
        AssetKind::Fxg { images: Vec::new() },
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

/// 2×2 opaque red PNG (`cm-v-fxg-10`-shaped bitmap fill).
const PNG_2X2: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0,
    0, 0, 114, 182, 13, 36, 0, 0, 0, 17, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 31, 132,
    25, 96, 12, 0, 71, 202, 7, 249, 103, 89, 110, 183, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96,
    130,
];

#[test]
fn fxg_bitmap_fill_defines_bits_before_its_shape() {
    // Reference order (`cm-v-fxg-10`): DefineBitsLossless2, DefineShape4 (the
    // bitmap-filled leaf), then the view DefineSprite. The fill's slot is
    // remapped to the bitmap's character id.
    const BITMAP_VIEW: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect x=\"10\" y=\"10\" width=\"30\" height=\"30\"><fill><BitmapFill source=\"@Embed('a.png')\"/></fill></Rect></Graphic>";
    let images = vec![("a.png".to_string(), PNG_2X2.to_vec())];
    let assets = vec![EmbedAsset::new(
        "fxg.views.x10",
        AssetKind::Fxg { images },
        BITMAP_VIEW.as_bytes().to_vec(),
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
    .expect("emit fxg bitmap");
    let names: Vec<&str> = tags
        .iter()
        .map(|tag| match tag {
            swf::Tag::DefineBitsLossless(_) => "DefineBitsLossless",
            swf::Tag::DefineShape(_) => "DefineShape",
            swf::Tag::DefineSprite(_) => "DefineSprite",
            _ => "other",
        })
        .collect();
    assert_eq!(names, ["DefineBitsLossless", "DefineShape", "DefineSprite"]);
    let bits_id = match &tags[0] {
        swf::Tag::DefineBitsLossless(bits) => bits.id,
        other => panic!("bitmap first, got {other:?}"),
    };
    match &tags[1] {
        swf::Tag::DefineShape(shape) => match &shape.styles.fill_styles[0] {
            swf::FillStyle::Bitmap { id, .. } => assert_eq!(*id, bits_id, "fill names the bitmap"),
            other => panic!("bitmap fill expected, got {other:?}"),
        },
        other => panic!("shape second, got {other:?}"),
    }
}
