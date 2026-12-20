//! Placement blend modes (fu12): Java `parseBlendMode`
//! (`GraphicContentNode.java:435-560`) + AUTO resolution
//! (`FXG2SWFTranscoder.java:355` leaf → NORMAL; `group`
//! `:427-440` → NORMAL when own alpha is 0/1, else LAYER).
//! Tier-1 modes ride the placement blend byte; tier-2
//! PixelBender modes (Flex advanced graphics) gate with no
//! blend byte, matching the reference placement shape. The
//! stock `swf` crate writes `Normal` as byte 0 where Java
//! writes 1 — both decode as normal (pre-existing, see
//! `emit/state.rs`).

use flex_media::fxg::{FxgTarget, fxg_to_swf, fxg_to_swf_with_images};

const NS: &str = "http://ns.adobe.com/fxg/2008";

fn doc(body: &str) -> String {
    format!("<Graphic xmlns=\"{NS}\" version=\"2.0\">{body}</Graphic>")
}

fn rect(blend: &str) -> String {
    format!(
        "<Rect width=\"40\" height=\"30\"{blend}><fill><SolidColor color=\"#FF0000\"/></fill></Rect>"
    )
}

fn has_blend_gate(swf: &flex_media::fxg::FxgSwf) -> bool {
    swf.main
        .gates
        .iter()
        .any(|g| g.element == "blendMode" && g.reason.contains("pixel-bender"))
}

#[test]
fn leaf_standard_blend_modes_ride_placement() {
    for (attr, expected) in [
        ("multiply", swf::BlendMode::Multiply),
        ("difference", swf::BlendMode::Difference),
        ("invert", swf::BlendMode::Invert),
        ("darken", swf::BlendMode::Darken),
        ("add", swf::BlendMode::Add),
        ("screen", swf::BlendMode::Screen),
        ("overlay", swf::BlendMode::Overlay),
        ("hardlight", swf::BlendMode::HardLight),
        ("normal", swf::BlendMode::Normal),
    ] {
        let view = doc(&rect(&format!(" blendMode=\"{attr}\"")));
        let swf = fxg_to_swf(view.as_bytes(), 1).expect("blended leaf");
        assert_eq!(
            swf.main.placements[0].blend_mode,
            Some(expected),
            "blendMode={attr}"
        );
        assert!(!has_blend_gate(&swf), "no gate for tier-1 {attr}");
    }
}

#[test]
fn leaf_absent_and_auto_blend_resolve_normal() {
    for blend in ["", " blendMode=\"auto\""] {
        let view = doc(&rect(blend));
        let swf = fxg_to_swf(view.as_bytes(), 1).expect("leaf");
        assert_eq!(
            swf.main.placements[0].blend_mode,
            Some(swf::BlendMode::Normal)
        );
    }
}

#[test]
fn leaf_pixel_bender_blend_gates_without_byte() {
    for attr in ["hue", "colordodge", "luminosity"] {
        let view = doc(&rect(&format!(" blendMode=\"{attr}\"")));
        let swf = fxg_to_swf(view.as_bytes(), 1).expect("pb leaf");
        assert_eq!(
            swf.main.placements[0].blend_mode, None,
            "blendMode={attr}: no byte"
        );
        assert!(
            has_blend_gate(&swf),
            "gate recorded for {attr}: {:?}",
            swf.main.gates
        );
    }
}

#[test]
fn group_blend_auto_resolution_by_alpha() {
    // Own alpha 0/1 → NORMAL; otherwise LAYER (desktop).
    for (group_attrs, expected) in [
        ("", swf::BlendMode::Normal),
        (" alpha=\"1\"", swf::BlendMode::Normal),
        (" alpha=\"0\"", swf::BlendMode::Normal),
        (" alpha=\"0.5\"", swf::BlendMode::Layer),
        (" blendMode=\"auto\" alpha=\"0.5\"", swf::BlendMode::Layer),
    ] {
        let view = doc(&format!("<Group{group_attrs}>{}</Group>", rect("")));
        let swf = fxg_to_swf(view.as_bytes(), 1).expect("group");
        assert_eq!(
            swf.main.placements[0].blend_mode,
            Some(expected),
            "group attrs:{group_attrs}"
        );
    }
}

#[test]
fn group_explicit_blend_modes_ride_placement() {
    for (attr, expected) in [
        ("layer", swf::BlendMode::Layer),
        ("multiply", swf::BlendMode::Multiply),
    ] {
        let view = doc(&format!("<Group blendMode=\"{attr}\">{}</Group>", rect("")));
        let swf = fxg_to_swf(view.as_bytes(), 1).expect("group");
        assert_eq!(swf.main.placements[0].blend_mode, Some(expected));
        // Children keep their own (resolved normal) blend.
        assert_eq!(
            swf.main.groups[0].placements[0].blend_mode,
            Some(swf::BlendMode::Normal)
        );
    }
}

#[test]
fn masked_group_blend_rides_group_placement() {
    let mask = "<mask><Group><Ellipse width=\"120\" height=\"90\"><fill><SolidColor color=\"#000000\"/></fill></Ellipse></Group></mask>";
    let view = doc(&format!(
        "<Group blendMode=\"multiply\">{mask}{}</Group>",
        rect("")
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("masked group");
    assert_eq!(
        swf.main.placements[0].blend_mode,
        Some(swf::BlendMode::Multiply)
    );
    assert_eq!(swf.main.placements[0].target, FxgTarget::Group(1));
}

fn png_2x2() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
    let mut out = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("encode png");
    out
}

#[test]
fn bitmap_clip_inner_placements_carry_blend() {
    // Java bitmap-clip path places image/stroke shapes with the
    // leaf context (blend included); the clip sprite rides a
    // fresh context (no blend byte).
    let view = doc(
        "<Rect width=\"40\" height=\"30\" blendMode=\"multiply\"><fill><BitmapFill source=\"a.png\" fillMode=\"clip\"/></fill><stroke><SolidColorStroke color=\"#0000FF\" weight=\"2\"/></stroke></Rect>",
    );
    let images = vec![("a.png".to_string(), png_2x2())];
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images).expect("clip leaf");
    let image_group = swf
        .main
        .groups
        .iter()
        .find(|g| g.placements.len() == 3)
        .expect("image sprite with clip + fill + stroke");
    assert_eq!(
        image_group.placements[0].blend_mode, None,
        "clip placement blendless"
    );
    assert_eq!(
        image_group.placements[1].blend_mode,
        Some(swf::BlendMode::Multiply)
    );
    assert_eq!(
        image_group.placements[2].blend_mode,
        Some(swf::BlendMode::Multiply)
    );
}

#[test]
fn richtext_placement_never_carries_blend_byte() {
    // Flex text context drops blendMode from the placement
    // (`FlexRichTextNode.java:78-94`); wrapper AS3 carries it.
    let view = doc(
        "<RichText blendMode=\"difference\" height=\"40\" width=\"300\" fontFamily=\"Arial\"><content><div><p><span>t</span></p></div></content></RichText>",
    );
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("text");
    assert_eq!(swf.main.placements[0].blend_mode, None);
    assert!(swf.main.gates.iter().all(|g| g.element != "blendMode"));
}

#[test]
fn definition_instance_blend_mode_gates() {
    let view = doc(&format!(
        "<Library><Definition name=\"MyDef\">{}</Definition></Library><MyDef blendMode=\"multiply\"/>",
        rect("")
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("instance");
    assert!(
        swf.main
            .gates
            .iter()
            .any(|g| g.element == "blendMode" && g.reason.contains("definition instance")),
        "gate recorded: {:?}",
        swf.main.gates
    );
}
