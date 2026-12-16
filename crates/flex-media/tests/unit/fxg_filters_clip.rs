//! FXG leaf-filter structure: gates, group/invisible placement,
//! `MaskFilter` deferral on clipped leaves (Java
//! `FXG2SWFTranscoder.java:195-244,880-1011` deferral paths).

use flex_media::fxg::*;

/// Encode a solid 2×2 RGBA PNG for the bitmap cases.
fn png_2x2() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
    let mut out = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("encode png");
    out
}

fn images() -> Vec<(String, Vec<u8>)> {
    vec![("a.png".to_string(), png_2x2())]
}

fn doc(body: &str) -> String {
    format!("<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\">{body}</Graphic>")
}

#[test]
fn empty_filters_emit_none() {
    // Empty `<filters/>` is Java's null list: no filter list, no gate.
    let view = doc(
        "<Rect x=\"10\" y=\"10\" width=\"40\" height=\"30\"><fill><SolidColor color=\"#FF0000\"/></fill><filters/></Rect>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("empty view");
    assert_eq!(swf.main.placements[0].filters, None);
    assert!(swf.main.gates.is_empty());
}

#[test]
fn unknown_filter_gates_loudly() {
    // Direct-API path (the compile validator rejects this first):
    // the whole list gates, the leaf still emits.
    let view = doc(
        "<Rect x=\"10\" y=\"10\" width=\"40\" height=\"30\"><fill><SolidColor color=\"#FF0000\"/></fill><filters><ConvolutionFilter/></filters></Rect>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("gated view");
    assert_eq!(swf.main.placements[0].filters, None);
    assert_eq!(swf.main.shapes.len(), 1);
    assert!(
        swf.main.gates.iter().any(|g| g.element == "filters"),
        "gate recorded: {:?}",
        swf.main.gates
    );
}

#[test]
fn quality_out_of_range_gates() {
    let view = doc(
        "<Rect x=\"10\" y=\"10\" width=\"40\" height=\"30\"><fill><SolidColor color=\"#FF0000\"/></fill><filters><BlurFilter quality=\"9\"/></filters></Rect>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("gated view");
    assert_eq!(swf.main.placements[0].filters, None);
    assert!(
        swf.main.gates.iter().any(|g| g.element == "BlurFilter"),
        "gate recorded: {:?}",
        swf.main.gates
    );
}

#[test]
fn group_filters_ride_group_placement() {
    // `group()` places the group sprite with its context filters
    // (`FXG2SWFTranscoder.java:454`); children carry none.
    let view = doc(
        "<Group><filters><BlurFilter blurX=\"3\"/></filters><Rect width=\"20\" height=\"20\"><fill><SolidColor color=\"#00FF00\"/></fill></Rect></Group>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("group view");
    let root = &swf.main.placements[0];
    assert!(matches!(
        root.filters.as_deref(),
        Some([swf::Filter::BlurFilter(_)])
    ));
    let inner = &swf.main.groups[0].placements[0];
    assert_eq!(inner.filters, None);
    assert!(swf.main.gates.is_empty(), "no spurious filters gate");
}

#[test]
fn invisible_leaf_keeps_filters() {
    // Invisible shapes still place with their context filters.
    let view = doc(
        "<Rect x=\"10\" y=\"10\" width=\"40\" height=\"30\" visible=\"false\"><fill><SolidColor color=\"#FF0000\"/></fill><filters><BlurFilter/></filters></Rect>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("invisible view");
    let place = &swf.main.placements[0];
    assert!(matches!(
        place.filters.as_deref(),
        Some([swf::Filter::BlurFilter(_)])
    ));
    let cx = place.color_transform.expect("alpha-0 transform");
    assert_eq!(cx.a_multiply.get(), 0);
}

#[test]
fn bitmap_fill_clip_defers_to_mask_filter_sprite() {
    // `placeDefineShape` deferral (`:997-1008`): MaskFilter sprite
    // wraps the image sprite under a fresh identity context.
    let view = doc(
        "<Rect x=\"10\" y=\"10\" width=\"40\" height=\"30\"><fill><BitmapFill source=\"a.png\" fillMode=\"clip\"/></fill><filters><BlurFilter blurX=\"4\"/></filters></Rect>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("clip view");
    assert_eq!(
        swf.main.groups.len(),
        3,
        "clip + image + mask-filter sprites"
    );
    assert_eq!(
        swf.main.order,
        vec![
            FxgPiece::Shape(0),
            FxgPiece::Group(0),
            FxgPiece::Bitmap(0),
            FxgPiece::Shape(1),
            FxgPiece::Group(1),
            FxgPiece::Group(2),
        ]
    );
    let root = &swf.main.placements[0];
    assert_eq!(root.target, FxgTarget::Group(2));
    assert_eq!(root.matrix.tx.get(), 0);
    assert_eq!(root.filters, None);
    // Image sprite placements carry no filters (deferred).
    for place in &swf.main.groups[1].placements {
        assert_eq!(place.filters, None);
    }
    // MaskFilter placement: identity, filter list present.
    let wrap = &swf.main.groups[2].placements[0];
    assert_eq!(wrap.target, FxgTarget::Group(1));
    assert_eq!(wrap.matrix.tx.get(), 0);
    assert!(matches!(
        wrap.filters.as_deref(),
        Some([swf::Filter::BlurFilter(_)])
    ));
}

#[test]
fn bitmap_image_clip_defers_to_mask_filter_sprite() {
    // `bitmapWithClip` deferral (`:233-243`).
    let view = doc(
        "<BitmapImage x=\"10\" y=\"5\" source=\"a.png\" fillMode=\"clip\" width=\"80\" height=\"90\"><filters><DropShadowFilter distance=\"3\"/></filters></BitmapImage>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("clip view");
    assert_eq!(
        swf.main.groups.len(),
        3,
        "clip + image + mask-filter sprites"
    );
    let root = &swf.main.placements[0];
    assert_eq!(root.target, FxgTarget::Group(2));
    let wrap = &swf.main.groups[2].placements[0];
    assert!(matches!(
        wrap.filters.as_deref(),
        Some([swf::Filter::DropShadowFilter(_)])
    ));
    assert_eq!(swf.main.groups[1].placements[0].filters, None);
}

#[test]
fn nine_slice_filters_on_shape_placement() {
    // 9-sliced bitmaps place with the leaf context directly —
    // no MaskFilter sprite.
    let view = doc(
        "<Group scaleGridLeft=\"3\" scaleGridTop=\"3\" scaleGridRight=\"12\" scaleGridBottom=\"12\"><BitmapImage source=\"a.png\" width=\"60\" height=\"70\"><filters><GlowFilter/></filters></BitmapImage></Group>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("9-slice view");
    assert_eq!(swf.main.groups.len(), 1, "only the group sprite");
    let place = &swf.main.groups[0].placements[0];
    assert!(matches!(
        place.filters.as_deref(),
        Some([swf::Filter::GlowFilter(_)])
    ));
}

#[test]
fn plain_image_filters_on_placement() {
    let view = doc(
        "<BitmapImage x=\"10\" y=\"5\" source=\"a.png\" width=\"30\" height=\"25\"><filters><BlurFilter blurX=\"4\" blurY=\"4\"/></filters></BitmapImage>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("plain view");
    assert!(matches!(
        swf.main.placements[0].filters.as_deref(),
        Some([swf::Filter::BlurFilter(_)])
    ));
}

#[test]
fn definition_instance_filters_gate() {
    // Instance filters ride the definition sprite in Java; the
    // inline expansion has no such placement and gates loudly,
    // while the definition's own leaf filters still emit.
    let view = doc(
        "<Library><Definition name=\"P\"><Rect width=\"20\" height=\"20\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect></Definition></Library><P x=\"10\" y=\"10\"><filters><BlurFilter/></filters></P>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("instance view");
    assert!(
        swf.main
            .gates
            .iter()
            .any(|g| g.reason.contains("definition instance")),
        "gate recorded: {:?}",
        swf.main.gates
    );
    assert_eq!(swf.main.placements[0].filters, None);
}
