//! FXG lowering structure: shape placement, bitmap-fill gates and group
//! sprites (public API only).

use flex_media::fxg::*;

/// `cm-v-fxg-00` view: a 50×50 solid rect at (10, 10) with `#FF0000` α0.8.
const VIEW_X0: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><Rect x=\"10\" y=\"10\" width=\"50\" height=\"50\"><fill><SolidColor color=\"#FF0000\" alpha=\"0.8\"/></fill></Rect></Graphic>";

#[test]
fn rect_shape_is_origin_based_and_placement_carries_position() {
    // Reference (`DefineShape4` of the `cm-v-fxg-00` view): bounds
    // (0, 1000, 0, 1000) twips, one solid fill, no line styles, and the
    // placement translates by (200, 200) twips (x = y = 10 px). The
    // position must live only in the matrix, never in the shape records.
    let swf = fxg_to_swf(VIEW_X0.as_bytes(), 1).expect("emit view");
    assert_eq!(swf.main.shapes.len(), 1);
    let shape = &swf.main.shapes[0];
    let b = &shape.shape_bounds;
    assert_eq!(
        (b.x_min.get(), b.x_max.get(), b.y_min.get(), b.y_max.get()),
        (0, 1000, 0, 1000)
    );
    assert_eq!(shape.styles.fill_styles.len(), 1);
    assert!(shape.styles.line_styles.is_empty());
    assert!(
        shape.shape.iter().all(|record| !matches!(
            record,
            swf::ShapeRecord::StyleChange(change) if change.new_styles.is_some()
        )),
        "style arrays belong to the shape header, not to a StyleChange"
    );
    let place = &swf.main.placements[0];
    assert_eq!((place.matrix.tx.get(), place.matrix.ty.get()), (200, 200));
}

#[test]
fn leaf_color_transform_child_rides_the_placement() {
    // `cm-v-fxg-16` first leaf: explicit ColorTransform (redMultiplier
    // 0.5, redOffset 10, rest defaults). Reference placement CXForm:
    // mult [128, 256, 256, 256], add [10, 0, 0, 0] (RGBA order in SWF).
    let text = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><Rect x=\"80\" y=\"10\" width=\"40\" height=\"40\"><fill><SolidColor color=\"#00FF00\"/></fill><colorTransform><ColorTransform redMultiplier=\"0.5\" redOffset=\"10\"/></colorTransform></Rect></Graphic>";
    let swf = fxg_to_swf(text.as_bytes(), 1).expect("emit colorTransform view");
    let place = &swf.main.placements[0];
    let cx = place.color_transform.expect("explicit transform");
    assert_eq!(cx.r_multiply.get(), 128);
    assert_eq!(cx.g_multiply.get(), 256);
    assert_eq!(cx.b_multiply.get(), 256);
    assert_eq!(cx.a_multiply.get(), 256);
    assert_eq!((cx.r_add, cx.g_add, cx.b_add, cx.a_add), (10, 0, 0, 0));
    assert_eq!(place.alpha, None);
}

#[test]
fn leaf_alpha_attribute_becomes_alpha_multiplier() {
    // `cm-v-fxg-16` second leaf (`alpha="0.5"`): reference placement
    // CXForm mult [256, 256, 256, 128], no adds.
    let text = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><Rect x=\"10\" y=\"70\" width=\"20\" height=\"20\" alpha=\"0.5\"><fill><SolidColor color=\"#00FFFF\"/></fill></Rect></Graphic>";
    let swf = fxg_to_swf(text.as_bytes(), 1).expect("emit alpha view");
    let place = &swf.main.placements[0];
    let cx = place.color_transform.expect("leaf alpha transform");
    assert_eq!(cx.a_multiply.get(), 128);
    assert_eq!(cx.r_multiply.get(), 256);
    assert_eq!((cx.r_add, cx.g_add, cx.b_add, cx.a_add), (0, 0, 0, 0));
}

#[test]
fn bitmap_fill_leaf_gates_without_failing_the_view() {
    // `cm-v-fxg-10`: a `BitmapFill` leaf must not abort the whole asset (the
    // reference compiles it). The leaf is gated; sibling art still emits.
    let text = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect x=\"10\" y=\"10\" width=\"30\" height=\"30\"><fill><BitmapFill source=\"@Embed('a.png')\"/></fill></Rect><Rect x=\"50\" y=\"50\" width=\"10\" height=\"10\"><fill><SolidColor color=\"#00FF00\"/></fill></Rect></Graphic>";
    let swf = fxg_to_swf(text.as_bytes(), 1).expect("bitmap fill gates, not errors");
    assert_eq!(swf.main.shapes.len(), 1, "only the solid leaf emits");
    assert!(swf.main.gates.iter().any(|g| g.element == "BitmapFill"));
}

/// `cm-v-fxg-04` view: a group with a rect and an ellipse.
const VIEW_X4: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><Group><Rect x=\"5\" y=\"55\" width=\"20\" height=\"20\"><fill><SolidColor color=\"#123456\"/></fill></Rect><Ellipse x=\"30\" y=\"55\" width=\"20\" height=\"20\"><fill><SolidColor color=\"#654321\"/></fill></Ellipse></Group></Graphic>";

#[test]
fn group_lowers_to_its_own_sprite_before_the_root() {
    // Reference (`cm-v-fxg-04`): shape 1 (rect), shape 2 (ellipse), sprite 3
    // (the group: two placements, framecount 0), sprite 4 (the view: one
    // placement of sprite 3). Children are defined before the sprite placing
    // them; the root sprite is last.
    let swf = fxg_to_swf(VIEW_X4.as_bytes(), 1).expect("emit group view");
    assert_eq!(swf.main.shapes.len(), 2);
    assert_eq!(swf.main.groups.len(), 1);
    assert_eq!(swf.main.groups[0].placements.len(), 2);
    assert_eq!(swf.main.placements.len(), 1);
    assert_eq!(swf.main.placements[0].target, FxgTarget::Group(0));
    assert_eq!(
        swf.main.order,
        vec![FxgPiece::Shape(0), FxgPiece::Shape(1), FxgPiece::Group(0)]
    );
}

/// Encode a solid 2×2 RGBA PNG for the bitmap-fill cases.
fn png_2x2() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
    let mut out = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("encode png");
    out
}

#[test]
fn bitmap_fill_defines_its_image_before_the_shape() {
    // `cm-v-fxg-10`: the reference defines `DefineBitsLossless2` (id 1), then
    // the bitmap-filled shape (id 2), then the view sprite. The fill names the
    // bitmap slot the linker remaps.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect x=\"10\" y=\"10\" width=\"30\" height=\"30\"><fill><BitmapFill source=\"@Embed('a.png')\"/></fill></Rect></Graphic>";
    let images = vec![("a.png".to_string(), png_2x2())];
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images).expect("bitmap view");
    assert_eq!(swf.main.bitmaps.len(), 1);
    assert_eq!(
        (swf.main.bitmaps[0].width, swf.main.bitmaps[0].height),
        (2, 2)
    );
    assert_eq!(
        swf.main.order,
        vec![FxgPiece::Bitmap(0), FxgPiece::Shape(0)]
    );
    match &swf.main.shapes[0].styles.fill_styles[0] {
        swf::FillStyle::Bitmap { id, .. } => assert_eq!(*id, 0, "slot of bitmap 0"),
        other => panic!("bitmap fill expected, got {other:?}"),
    }
}

#[test]
fn bitmap_image_element_is_a_rect_filled_with_its_image() {
    // `cm-v-fxg-17`: `<BitmapImage source="@Embed('a.png')">` lowers like a
    // rect of its size with the image as fill.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><BitmapImage source=\"@Embed('a.png')\" x=\"10\" y=\"10\" width=\"20\" height=\"20\"/></Graphic>";
    let images = vec![("a.png".to_string(), png_2x2())];
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images).expect("image view");
    assert_eq!(swf.main.bitmaps.len(), 1);
    assert_eq!(swf.main.shapes.len(), 1);
    assert_eq!(swf.main.placements.len(), 1);
}

#[test]
fn missing_bitmap_image_gates_the_leaf() {
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect width=\"10\" height=\"10\"><fill><BitmapFill source=\"@Embed('gone.png')\"/></fill></Rect></Graphic>";
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &[]).expect("gates, not errors");
    assert!(swf.main.shapes.is_empty());
    assert!(swf.main.gates.iter().any(|g| g.element == "BitmapFill"));
}

#[test]
fn text_element_lowers_to_an_empty_placed_sprite() {
    // `cm-v-fxg-14`: text is a generated wrapper; the SWF keeps an empty
    // frameless sprite for the element, placed by the view root.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText color=\"#112233\"><content><p><span>x</span></p></content></RichText></Graphic>";
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("text view");
    assert!(swf.main.shapes.is_empty());
    assert_eq!(swf.main.groups.len(), 1);
    assert!(swf.main.groups[0].placements.is_empty());
    assert_eq!(swf.main.placements[0].target, FxgTarget::Group(0));
}

#[test]
fn unfilled_rect_defines_an_empty_shape() {
    // `cm-i-fxg-bad-ver-00`: `<Rect/>` with no paint still defines a shape.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect/></Graphic>";
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("empty rect");
    assert_eq!(swf.main.shapes.len(), 1);
    assert!(swf.main.shapes[0].styles.fill_styles.is_empty());
    assert_eq!(swf.main.placements.len(), 1);
}

#[test]
fn ellipse_records_match_java_shape_builder() {
    // `cm-v-fxg-01`: stroke-expanded shape bounds over raw edge bounds,
    // first record selects fill0 + line, 16 quadratic records from the
    // fixed cubic approximation (ShapeBuilder delta rounding).
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Ellipse x=\"60\" y=\"10\" width=\"30\" height=\"20\"><fill><SolidColor color=\"#00FF00\"/></fill><stroke><SolidColorStroke color=\"#000000\" weight=\"2\" caps=\"round\" joints=\"round\"/></stroke></Ellipse></Graphic>";
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("ellipse view");
    let shape = &swf.main.shapes[0];
    let b = &shape.shape_bounds;
    assert_eq!(
        (b.x_min.get(), b.x_max.get(), b.y_min.get(), b.y_max.get()),
        (-20, 620, -20, 420)
    );
    let e = &shape.edge_bounds;
    assert_eq!(
        (e.x_min.get(), e.x_max.get(), e.y_min.get(), e.y_max.get()),
        (0, 600, 0, 400)
    );
    let swf::ShapeRecord::StyleChange(first) = &shape.shape[0] else {
        panic!("first record is a style change");
    };
    assert_eq!(first.fill_style_0, Some(1));
    assert_eq!(first.line_style, Some(1));
    assert_eq!(
        shape.shape[1],
        swf::ShapeRecord::CurvedEdge {
            control_delta: swf::PointDelta::new(swf::Twips::new(0), swf::Twips::new(41)),
            anchor_delta: swf::PointDelta::new(swf::Twips::new(-24), swf::Twips::new(36)),
        }
    );
    assert!(
        shape
            .shape
            .iter()
            .skip(1)
            .all(|r| matches!(r, swf::ShapeRecord::CurvedEdge { .. }))
    );
}

#[test]
fn linear_gradient_matrix_matches_java_type_helper() {
    // `cm-v-fxg-02`: x=y=0, scaleX=100 over a 100×20 rect. Java:
    // a=4000, d=65536, tx=1000, ty=16384 raw SWF fixed/twips.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect width=\"100\" height=\"20\"><fill><LinearGradient x=\"0\" y=\"0\" scaleX=\"100\"><GradientEntry color=\"#FF0000\" ratio=\"0\"/><GradientEntry color=\"#0000FF\" ratio=\"1\"/></LinearGradient></fill></Rect></Graphic>";
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("gradient view");
    let swf::FillStyle::LinearGradient(g) = &swf.main.shapes[0].styles.fill_styles[0] else {
        panic!("linear gradient fill expected");
    };
    assert_eq!(g.matrix.a.get(), 4000);
    assert_eq!(g.matrix.d.get(), 65536);
    assert_eq!((g.matrix.tx.get(), g.matrix.ty.get()), (1000, 16384));
}

#[test]
fn miter_path_bounds_and_line_style_match_java() {
    // `cm-v-fxg-22`: record-walk edge bounds, miter-joint expansion of
    // shape bounds, generic line-style flags, zero-length close record.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Path data=\"M10 80 C40 10 65 10 95 80 S150 150 180 80 Q100 100 50 150 T10 80 Z\"><stroke><SolidColorStroke color=\"#000000\" weight=\"2\" scaleMode=\"horizontal\" caps=\"square\" joints=\"miter\" miterLimit=\"5\" pixelHinting=\"true\"/></stroke><fill><SolidColor color=\"#FFCC00\"/></fill></Path></Graphic>";
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("miter path view");
    let shape = &swf.main.shapes[0];
    let (s, e) = (&shape.shape_bounds, &shape.edge_bounds);
    assert_eq!(
        (s.x_min.get(), s.x_max.get(), s.y_min.get(), s.y_max.get()),
        (146, 3634, 530, 3314)
    );
    assert_eq!(
        (e.x_min.get(), e.x_max.get(), e.y_min.get(), e.y_max.get()),
        (166, 3600, 550, 3294)
    );
    let ls = &shape.styles.line_styles[0];
    assert_eq!(ls.width().get(), 40);
    assert_eq!(ls.start_cap(), swf::LineCapStyle::Square);
    assert_eq!(ls.end_cap(), swf::LineCapStyle::Square);
    assert_eq!(
        ls.join_style(),
        swf::LineJoinStyle::Miter(swf::Fixed8::from_f32(5.0))
    );
    assert!(ls.is_pixel_hinted());
    assert!(matches!(
        shape.shape.last(),
        Some(swf::ShapeRecord::StraightEdge { delta })
            if delta.dx.get() == 0 && delta.dy.get() == 0
    ));
}

#[test]
fn bitmap_fill_matrix_uses_java_scale_mode() {
    // `cm-v-fxg-10`: 30×30 rect (600 twips), 2×2 image, v2 scale mode:
    // Java scale = 600/2 = 300 (raw 300·65536), clipped fill type.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect width=\"30\" height=\"30\"><fill><BitmapFill source=\"@Embed('a.png')\"/></fill></Rect></Graphic>";
    let images = vec![("a.png".to_string(), png_2x2())];
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images).expect("bitmap view");
    let swf::FillStyle::Bitmap {
        matrix,
        is_repeating,
        ..
    } = &swf.main.shapes[0].styles.fill_styles[0]
    else {
        panic!("bitmap fill expected");
    };
    assert_eq!(matrix.a.get(), 19_660_800);
    assert_eq!(matrix.d.get(), 19_660_800);
    assert!(!is_repeating);
}

#[test]
fn bitmap_fill_matrix_repeat_rotation_matches_java() {
    // `cm-v-fxg-23` first leaf: repeat, rotation 15, scaleX 2 (scaleY
    // default 20): scale(40,20) then rotate(15), raw fixed values.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect width=\"60\" height=\"40\"><fill><BitmapFill source=\"@Embed('a.png')\" fillMode=\"repeat\" rotation=\"15\" scaleX=\"2\"/></fill></Rect></Graphic>";
    let images = vec![("a.png".to_string(), png_2x2())];
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images).expect("bitmap view");
    let swf::FillStyle::Bitmap {
        matrix,
        is_repeating,
        ..
    } = &swf.main.shapes[0].styles.fill_styles[0]
    else {
        panic!("bitmap fill expected");
    };
    assert!(is_repeating);
    assert_eq!(
        (
            matrix.a.get(),
            matrix.b.get(),
            matrix.c.get(),
            matrix.d.get()
        ),
        (2_532_116, 678_478, -339_239, 1_266_058)
    );
}

#[test]
fn invisible_rect_loses_paint_and_rides_alpha_zero() {
    // `cm-v-fxg-23` third leaf (`visible="false"`): Java nulls fill and
    // stroke, and overwrites the placement CXForm with alpha 0.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect width=\"20\" height=\"20\" visible=\"false\"><fill><SolidColor color=\"#000000\"/></fill></Rect></Graphic>";
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("invisible rect");
    let shape = &swf.main.shapes[0];
    assert!(shape.styles.fill_styles.is_empty());
    assert!(shape.styles.line_styles.is_empty());
    let swf::ShapeRecord::StyleChange(first) = &shape.shape[0] else {
        panic!("first record is a style change");
    };
    assert_eq!(first.fill_style_0, None);
    let cx = swf.main.placements[0]
        .color_transform
        .expect("alpha-zero transform");
    assert_eq!(cx.a_multiply.get(), 0);
    assert_eq!(cx.r_multiply.get(), 256);
}

#[test]
fn mask_children_are_placed_like_plain_children() {
    // `cm-v-fxg-05`: the mask's shape is a plain child of the group (no clip
    // layer in the reference output).
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Group><Rect width=\"100\" height=\"100\"><fill><SolidColor color=\"#AAAAAA\"/></fill></Rect><mask><Rect x=\"10\" y=\"60\" width=\"30\" height=\"30\"/></mask></Group></Graphic>";
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("mask view");
    assert_eq!(swf.main.shapes.len(), 2);
    assert_eq!(swf.main.groups.len(), 1);
    assert_eq!(swf.main.groups[0].placements.len(), 2);
    assert!(swf.main.gates.iter().all(|g| g.element != "mask"));
}

#[test]
fn placement_translation_truncates_toward_zero() {
    // Java `FXGMatrix.toSWFMatrix` casts `(int)(t * 20)`
    // (`FXGMatrix.java:214-215`): 61.125px -> 1222 twips (not 1223),
    // 12.394px -> 247, negatives truncate toward zero.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"1.0\" viewWidth=\"188.305\" viewHeight=\"142.373\"><Group x=\"61.125\" y=\"12.394\"><Rect width=\"20\" height=\"20\"/></Group><Rect x=\"-1.251\" y=\"-0.04\" width=\"20\" height=\"20\"/></Graphic>";
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("fractional offsets");
    let group_place = &swf.main.placements[0];
    assert_eq!(
        (group_place.matrix.tx.get(), group_place.matrix.ty.get()),
        (1222, 247)
    );
    let leaf_place = &swf.main.placements[1];
    assert_eq!(
        (leaf_place.matrix.tx.get(), leaf_place.matrix.ty.get()),
        (-25, 0)
    );
}

#[test]
fn text_placement_drops_own_transform_blend_and_alpha() {
    // `FlexTextGraphicNode.createGraphicContext`
    // (`FlexTextGraphicNode.java:119-136`): x/y/scale/rotation/
    // blendMode/alpha are dropped; an explicit colorTransform
    // child still rides the placement. Shape placements keep the
    // AUTO-resolved NORMAL blend.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"1.0\" viewWidth=\"100\" viewHeight=\"100\"><TextGraphic x=\"5\" y=\"7\" alpha=\"0.5\"><content><p><span>Hi</span></p></content></TextGraphic><Rect width=\"20\" height=\"20\"/></Graphic>";
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("text view");
    let text_place = &swf.main.placements[0];
    assert_eq!(text_place.blend_mode, None);
    assert_eq!(text_place.alpha, None);
    assert_eq!(text_place.color_transform, None);
    assert_eq!(
        (text_place.matrix.tx.get(), text_place.matrix.ty.get()),
        (0, 0)
    );
    let rect_place = &swf.main.placements[1];
    assert_eq!(rect_place.blend_mode, Some(swf::BlendMode::Normal));
}
