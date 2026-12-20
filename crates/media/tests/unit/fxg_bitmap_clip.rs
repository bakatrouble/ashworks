//! `BitmapFill` clip/scale structure (Java `placeDefineShape`,
//! `FXG2SWFTranscoder.java:880-1011`): non-repeating fills split into
//! clip sprite + image shape (+ stroke shape); plain sources resolve
//! beside the FXG (`parseSource`, `:1494-1518`); one `DefineBits` per
//! source. Public API only.

use flex_media::fxg::*;

/// Encode a solid 2×2 RGBA PNG for the bitmap-fill cases.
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

/// Reference (`mf-fxg-gradient-matrices` leaf 6): clip fill with a
/// `Matrix` child.
fn clip_swf() -> FxgSwf {
    let view = doc(
        "<Rect x=\"410\" y=\"0\" width=\"60\" height=\"50\"><fill><BitmapFill source=\"a.png\" fillMode=\"clip\"><Matrix a=\"1\" b=\"0\" c=\"0\" d=\"1\" tx=\"2\" ty=\"2\"/></BitmapFill></fill></Rect>",
    );
    fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("clip view")
}

#[test]
fn clip_mode_fill_piece_order() {
    // Clip shape, clip sprite, bits, image shape, image sprite —
    // the reference tag order for `mf-fxg-gradient-matrices`.
    let swf = clip_swf();
    assert_eq!(swf.main.bitmaps.len(), 1);
    assert_eq!(swf.main.shapes.len(), 2, "clip shape + image shape");
    assert_eq!(swf.main.groups.len(), 2, "clip sprite + image sprite");
    assert_eq!(
        swf.main.order,
        vec![
            FxgPiece::Shape(0),
            FxgPiece::Group(0),
            FxgPiece::Bitmap(0),
            FxgPiece::Shape(1),
            FxgPiece::Group(1),
        ]
    );
}

#[test]
fn clip_mode_fill_splits_into_clip_and_image_sprites() {
    // BitmapFill sprite masks with clip-to-2 and rides the root
    // stage under a fresh identity context.
    let swf = clip_swf();
    // Image sprite: clip group at depth 1 (clip depth 2), image
    // shape at depth 2 carrying the leaf transform.
    let img = &swf.main.groups[1].placements;
    assert_eq!(img.len(), 2);
    assert_eq!(img[0].target, FxgTarget::Group(0));
    assert_eq!(img[0].clip_depth, Some(2));
    assert_eq!(img[0].blend_mode, None);
    assert_eq!(img[1].target, FxgTarget::Shape(1));
    assert_eq!(img[1].matrix.tx.get(), 410 * 20);
    assert_eq!(img[1].blend_mode, Some(swf::BlendMode::Normal));
    // Root stage: only the image sprite, identity matrix, no blend.
    assert_eq!(swf.main.placements.len(), 1);
    let root = &swf.main.placements[0];
    assert_eq!(root.target, FxgTarget::Group(1));
    assert_eq!(root.matrix.tx.get(), 0);
    assert_eq!(root.blend_mode, None);
}

#[test]
fn clip_mode_fill_clip_shape_and_matrices() {
    let swf = clip_swf();
    // Clip shape: solid black rect of the image size (2x2 px).
    let clip = &swf.main.shapes[0];
    let b = &clip.shape_bounds;
    assert_eq!(
        (b.x_min.get(), b.x_max.get(), b.y_min.get(), b.y_max.get()),
        (0, 40, 0, 40)
    );
    assert!(matches!(
        &clip.styles.fill_styles[0],
        swf::FillStyle::Color(c) if *c == swf::Color { r: 0, g: 0, b: 0, a: 255 }
    ));
    // Clip sprite: clip shape placed by the clip matrix alone
    // (bitmapFillMatrix linear /20, translation reset to fill tx/ty).
    let clip_place = &swf.main.groups[0].placements[0];
    assert_eq!(clip_place.target, FxgTarget::Shape(0));
    assert_eq!(clip_place.depth, 1);
    assert_eq!(
        (clip_place.matrix.tx.get(), clip_place.matrix.ty.get()),
        (40, 40)
    );
    assert_eq!(clip_place.matrix.a.to_f32(), 1.0);
    assert_eq!(clip_place.clip_depth, None);
    // Image shape fill: bitmap slot 0, Matrix-child bitmapFillMatrix.
    match &swf.main.shapes[1].styles.fill_styles[0] {
        swf::FillStyle::Bitmap {
            id,
            matrix,
            is_repeating,
            ..
        } => {
            assert_eq!(*id, 0);
            assert!(!is_repeating);
            assert_eq!(matrix.a.to_f32(), 20.0);
            assert_eq!((matrix.tx.get(), matrix.ty.get()), (40, 40));
        }
        other => panic!("bitmap fill expected, got {other:?}"),
    }
}

#[test]
fn scale_fill_with_rotation_clips() {
    // `mf-fxg-gradient-matrices` leaf 5: v2 scale + rotation=-30 is a
    // transformed scale fill (`ImageHelper.java:211-219`), so it
    // clips; the clip placement carries rotation/20 linear parts.
    let view = doc(
        "<Rect x=\"340\" y=\"0\" width=\"60\" height=\"50\"><fill><BitmapFill source=\"a.png\" fillMode=\"scale\" rotation=\"-30\"/></fill></Rect>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("scale view");
    assert_eq!(swf.main.groups.len(), 2, "clip structure present");
    assert_eq!(swf.main.placements[0].target, FxgTarget::Group(1));
    let clip_place = &swf.main.groups[0].placements[0];
    // bitmapFillMatrix a = (1200/2)*cos(30°) ≈ 519.6; clip a = /20 ≈ 25.98.
    let a = clip_place.matrix.a.to_f32();
    assert!((a - 25.9808).abs() < 0.01, "clip a ≈ 25.98, got {a}");
    let image_group = &swf.main.groups[1].placements;
    assert_eq!(image_group[0].clip_depth, Some(2));
    assert_eq!(image_group[1].matrix.tx.get(), 340 * 20);
}

#[test]
fn plain_scale_fill_stays_flat() {
    // v2 scale with no transform attributes: flat clipped bitmap
    // fill, no sprites (`ImageHelper.java:213-217`).
    let view = doc(
        "<Rect x=\"10\" y=\"0\" width=\"60\" height=\"50\"><fill><BitmapFill source=\"a.png\" fillMode=\"scale\"/></fill></Rect>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("flat view");
    assert!(swf.main.groups.is_empty());
    assert_eq!(swf.main.shapes.len(), 1);
    assert_eq!(swf.main.placements[0].target, FxgTarget::Shape(0));
    match &swf.main.shapes[0].styles.fill_styles[0] {
        swf::FillStyle::Bitmap {
            matrix,
            is_repeating,
            ..
        } => {
            assert!(!is_repeating);
            // Scale-to-path defaults: 1200tw/2px, 1000tw/2px.
            assert_eq!(matrix.a.to_f32(), 600.0);
            assert_eq!(matrix.d.to_f32(), 500.0);
        }
        other => panic!("bitmap fill expected, got {other:?}"),
    }
}

#[test]
fn repeat_fill_stays_flat_and_repeating() {
    let view = doc(
        "<Rect x=\"10\" y=\"0\" width=\"60\" height=\"50\"><fill><BitmapFill source=\"a.png\" fillMode=\"repeat\"/></fill></Rect>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("repeat view");
    assert!(swf.main.groups.is_empty());
    match &swf.main.shapes[0].styles.fill_styles[0] {
        swf::FillStyle::Bitmap {
            matrix,
            is_repeating,
            ..
        } => {
            assert!(is_repeating);
            assert_eq!(matrix.a.to_f32(), 20.0);
        }
        other => panic!("bitmap fill expected, got {other:?}"),
    }
}

#[test]
fn clip_fill_with_stroke_splits_the_stroke_shape() {
    // Java `:965-994`: with a stroke, a third shape (line styles
    // only) joins the image sprite behind the fill shape.
    let view = doc(
        "<Rect x=\"10\" y=\"0\" width=\"60\" height=\"50\"><fill><BitmapFill source=\"a.png\" fillMode=\"clip\"/></fill><stroke><SolidColorStroke color=\"#00FF00\" weight=\"4\"/></stroke></Rect>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("clip+stroke view");
    assert_eq!(swf.main.shapes.len(), 3, "clip + image + stroke shapes");
    assert_eq!(
        swf.main.order,
        vec![
            FxgPiece::Shape(0),
            FxgPiece::Group(0),
            FxgPiece::Bitmap(0),
            FxgPiece::Shape(1),
            FxgPiece::Shape(2),
            FxgPiece::Group(1),
        ]
    );
    let img = &swf.main.groups[1].placements;
    assert_eq!(img.len(), 3);
    assert_eq!(img[0].clip_depth, Some(2));
    assert_eq!(img[2].target, FxgTarget::Shape(2));
    let stroke = &swf.main.shapes[2];
    assert!(stroke.styles.fill_styles.is_empty());
    assert_eq!(stroke.styles.line_styles.len(), 1);
    // Image shape carries no line styles.
    assert!(swf.main.shapes[1].styles.line_styles.is_empty());
}

#[test]
fn same_source_defines_one_bitmap() {
    // Two leaves naming one source: a single DefineBits (reference
    // `mf-fxg-gradient-matrices` has one for both bitmap leaves).
    let view = doc(
        "<Rect x=\"0\" y=\"0\" width=\"60\" height=\"50\"><fill><BitmapFill source=\"a.png\" fillMode=\"clip\"/></fill></Rect><Rect x=\"100\" y=\"0\" width=\"60\" height=\"50\"><fill><BitmapFill source=\"a.png\" fillMode=\"clip\"/></fill></Rect>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("dedup view");
    assert_eq!(swf.main.bitmaps.len(), 1);
    let bitmap_pieces = swf
        .main
        .order
        .iter()
        .filter(|p| matches!(p, FxgPiece::Bitmap(0)))
        .count();
    assert_eq!(bitmap_pieces, 1);
}

#[test]
fn v1_repeat_false_clips_and_scales_to_path() {
    // v1 document: `repeat="false"` clips (`ImageHelper.java:223`),
    // and the fill matrix takes the scale-to-path defaults despite
    // the v1 branch — Java's `!= FXGVersion.v1_0` identity compare
    // never matches a parsed version (`TypeHelper.java:266`,
    // `FXGVersion.java:71-74`).
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"1.0\"><Rect x=\"10\" y=\"0\" width=\"60\" height=\"50\"><fill><BitmapFill source=\"a.png\" repeat=\"false\"/></fill></Rect></Graphic>";
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("v1 view");
    assert_eq!(swf.main.groups.len(), 2, "clip structure present");
    match &swf.main.shapes[1].styles.fill_styles[0] {
        swf::FillStyle::Bitmap { matrix, .. } => {
            assert_eq!(matrix.a.to_f32(), 600.0);
            assert_eq!(matrix.d.to_f32(), 500.0);
        }
        other => panic!("bitmap fill expected, got {other:?}"),
    }
}

#[test]
fn zero_scale_matrix_child_emits_identity_scale() {
    // Java `FXGMatrix.toSWFMatrix` omits the scale section when
    // `a == 0 && d == 0` (`FXGMatrix.java:205-209`); readers decode
    // that as scale 1.0, so the emitted matrix carries a=d=1.
    let view = doc(
        "<Rect x=\"10\" y=\"0\" width=\"60\" height=\"50\"><fill><BitmapFill source=\"a.png\" fillMode=\"clip\"><Matrix a=\"0\" b=\"1\" c=\"-1\" d=\"0\" tx=\"3\" ty=\"4\"/></BitmapFill></fill></Rect>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("zero-scale view");
    match &swf.main.shapes[1].styles.fill_styles[0] {
        swf::FillStyle::Bitmap { matrix, .. } => {
            assert_eq!(matrix.a.to_f32(), 1.0);
            assert_eq!(matrix.d.to_f32(), 1.0);
            assert_eq!(matrix.b.to_f32(), 20.0);
            assert_eq!(matrix.c.to_f32(), -20.0);
            assert_eq!((matrix.tx.get(), matrix.ty.get()), (60, 80));
        }
        other => panic!("bitmap fill expected, got {other:?}"),
    }
}
