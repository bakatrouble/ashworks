//! Masked leaves and root masks (Java `graphicContentNodes`
//! `:363-402`, `mask()` `:532-614`, `transcode` `:167-180`):
//! leaf-mask `MaskFilter` deferral, root mask clip depth, and
//! mask-content (`isPartofClipMask`) degradation.

use flex_media::fxg::*;

const MASK: &str = "<mask><Group><Ellipse width=\"120\" height=\"90\"><fill><SolidColor color=\"#000000\"/></fill></Ellipse></Group></mask>";
const BLUR: &str = "<filters><BlurFilter blurX=\"3\"/></filters>";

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

fn has_blur(place: &FxgPlacement) -> bool {
    matches!(place.filters.as_deref(), Some([swf::Filter::BlurFilter(_)]))
}

fn rect_filtered() -> String {
    format!(
        "<Rect x=\"10\" y=\"10\" width=\"40\" height=\"30\">{MASK}<fill><SolidColor color=\"#FF0000\"/></fill>{BLUR}</Rect>"
    )
}

#[test]
fn leaf_mask_with_filters_defers_to_mask_filter() {
    let view = doc(&rect_filtered());
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("masked leaf");
    assert_eq!(swf.main.groups.len(), 2, "mask sprite + MaskFilter sprite");
    assert_eq!(
        swf.main.order,
        vec![
            FxgPiece::Shape(0),
            FxgPiece::Group(0),
            FxgPiece::Shape(1),
            FxgPiece::Group(1),
        ]
    );
    let root = &swf.main.placements[0];
    assert_eq!(root.target, FxgTarget::Group(1));
    assert!(has_blur(root));
    assert_eq!(root.matrix.tx.get(), 0);
    let inner = &swf.main.groups[1].placements;
    assert_eq!(inner.len(), 2);
    // Mask placement carries the leaf transform (concat, `:546-572`).
    assert_eq!(inner[0].target, FxgTarget::Group(0));
    assert_eq!(
        (inner[0].matrix.tx.get(), inner[0].matrix.ty.get()),
        (200, 200)
    );
    assert_eq!(inner[0].clip_depth, Some(2));
    assert_eq!(inner[0].filters, None);
    assert_eq!(inner[1].target, FxgTarget::Shape(1));
    assert_eq!(inner[1].filters, None, "leaf list deferred outward");
    assert!(swf.main.gates.is_empty());
}

#[test]
fn leaf_mask_without_filters_places_directly() {
    let view = doc(&format!(
        "<Rect x=\"10\" y=\"10\" width=\"40\" height=\"30\">{MASK}<fill><SolidColor color=\"#FF0000\"/></fill></Rect>"
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("masked leaf");
    assert_eq!(swf.main.groups.len(), 1, "mask sprite only");
    assert_eq!(swf.main.placements.len(), 2);
    assert_eq!(swf.main.placements[0].target, FxgTarget::Group(0));
    assert_eq!(swf.main.placements[0].clip_depth, Some(2));
    assert_eq!(swf.main.placements[1].target, FxgTarget::Shape(1));
    assert_eq!(swf.main.placements[1].filters, None);
}

#[test]
fn leaf_mask_clip_fill_composes_deferrals() {
    // Outer leaf-mask deferral suppresses the leaf's own clip
    // deferral (`node.filters = null` before `rect()`, `:367-370`):
    // one MaskFilter wrap around [mask, clip image sprite].
    let view = doc(&format!(
        "<Rect x=\"10\" y=\"10\" width=\"40\" height=\"30\">{MASK}<fill><BitmapFill source=\"a.png\" fillMode=\"clip\"/></fill>{BLUR}</Rect>"
    ));
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("masked clip leaf");
    assert_eq!(swf.main.groups.len(), 4, "mask + clip + image + MaskFilter");
    assert_eq!(swf.main.placements[0].target, FxgTarget::Group(3));
    assert!(has_blur(&swf.main.placements[0]));
    let wrap = &swf.main.groups[3].placements;
    assert_eq!(wrap[0].target, FxgTarget::Group(0));
    assert_eq!(wrap[0].clip_depth, Some(2));
    assert_eq!(wrap[1].target, FxgTarget::Group(2));
    assert_eq!(wrap[1].filters, None);
    let image_group = &swf.main.groups[2].placements;
    assert_eq!(image_group[0].clip_depth, Some(2));
    assert_eq!(image_group[1].filters, None, "no second filter application");
}

#[test]
fn root_mask_clips_all_children_direct_filters() {
    // Root mask is placed first with clip covering content
    // children; filtered children carry directly (no deferral).
    let view = doc(&format!(
        "{MASK}<Rect x=\"0\" y=\"0\" width=\"40\" height=\"30\"><fill><SolidColor color=\"#FF0000\"/></fill>{BLUR}</Rect>"
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("root mask");
    assert_eq!(swf.main.groups.len(), 1, "mask sprite only");
    assert_eq!(swf.main.placements.len(), 2);
    assert_eq!(swf.main.placements[0].target, FxgTarget::Group(0));
    assert_eq!(swf.main.placements[0].clip_depth, Some(2));
    assert_eq!(swf.main.placements[0].matrix.tx.get(), 0);
    assert!(has_blur(&swf.main.placements[1]));
}

#[test]
fn mask_content_bitmap_image_is_solid() {
    // `isPartofClipMask` bitmaps take the solid-rect arm
    // (`bitmap()` `:290-310`): black rect, image never defined.
    let view = doc(
        "<Group><mask><Group><BitmapImage source=\"a.png\" fillMode=\"clip\" width=\"80\" height=\"90\"/></Group></mask><Rect width=\"40\" height=\"30\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect></Group>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("mask content");
    assert!(swf.main.bitmaps.is_empty(), "mask bitmap never defined");
    let shape = &swf.main.shapes[0];
    assert!(matches!(
        &shape.styles.fill_styles[0],
        swf::FillStyle::Color(c) if *c == swf::Color { r: 0, g: 0, b: 0, a: 255 }
    ));
    let b = &shape.shape_bounds;
    assert_eq!(
        (b.x_min.get(), b.x_max.get(), b.y_min.get(), b.y_max.get()),
        (0, 40, 0, 40),
        "min(image, node) size"
    );
}

#[test]
fn mask_content_bitmap_fill_stays_flat() {
    // `placeDefineShape` clip path is disabled for mask content
    // (`!isPartofClipMask`, `:880`): flat bitmap fill, no sprites.
    let view = doc(
        "<Group><mask><Group><Rect width=\"40\" height=\"30\"><fill><BitmapFill source=\"a.png\" fillMode=\"clip\"/></fill></Rect></Group></mask><Rect width=\"20\" height=\"20\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect></Group>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("mask content");
    assert_eq!(swf.main.groups.len(), 2, "mask sprite + outer group only");
    assert!(matches!(
        &swf.main.shapes[0].styles.fill_styles[0],
        swf::FillStyle::Bitmap { .. }
    ));
    assert_eq!(swf.main.groups[0].placements.len(), 1);
    assert_eq!(swf.main.groups[0].placements[0].clip_depth, None);
}

#[test]
fn leaf_mask_fill_stroke_clip_depth_is_depth_plus_one() {
    // Fu10 corrective pin: Java `mask()` leaf else-branch
    // (`FXG2SWFTranscoder.java:599-603`) sets
    // `clipDepth = po3.depth + 1` — the `GraphicNode` branch
    // (`:593-597`, `depthCounter + children.size()`) is root-only,
    // so leaf fill/stroke/filter children never widen the clip.
    // Both-compiler decoded values: mask depth 1, clip to 2.
    for stroke in [
        "<stroke><SolidColorStroke color=\"#0000FF\" weight=\"2\"/></stroke>",
        "",
    ] {
        let view = doc(&format!(
            "<Rect x=\"10\" y=\"10\" width=\"40\" height=\"30\">{MASK}<fill><SolidColor color=\"#FF0000\"/></fill>{stroke}{BLUR}</Rect>"
        ));
        let swf = fxg_to_swf(view.as_bytes(), 1).expect("masked leaf");
        assert_eq!(swf.main.groups.len(), 2, "mask sprite + MaskFilter sprite");
        let inner = &swf.main.groups[1].placements;
        assert_eq!(inner[0].depth, 1);
        assert_eq!(inner[0].clip_depth, Some(2), "leaf clip = depth + 1");
        let leaf_shape = &swf.main.shapes[1];
        assert!(!leaf_shape.styles.fill_styles.is_empty());
        assert_eq!(
            leaf_shape.styles.line_styles.is_empty(),
            stroke.is_empty(),
            "stroke presence mirrors the variant"
        );
    }
}

#[test]
fn root_mask_two_children_clip_covers_both() {
    // Root `GraphicNode` branch (`:593-597`): clip depth =
    // depthCounter + graphic children size (2 content rects).
    let view = doc(&format!(
        "{MASK}<Rect width=\"40\" height=\"30\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect><Rect x=\"50\" width=\"40\" height=\"30\"><fill><SolidColor color=\"#00FF00\"/></fill></Rect>"
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("root mask");
    assert_eq!(swf.main.groups.len(), 1, "mask sprite only");
    assert_eq!(swf.main.placements.len(), 3);
    assert_eq!(swf.main.placements[0].depth, 1);
    assert_eq!(swf.main.placements[0].clip_depth, Some(3));
}
