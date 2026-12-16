//! `BitmapImage`/`BitmapGraphic` element structure (Java
//! `FXG2SWFTranscoder.bitmap`/`bitmapWithClip`,
//! `ImageHelper.createShapeForImage`/`create9SlicedShape`): clip
//! sprites for oversized clip-mode rects, 9-sliced shapes under a
//! group scale grid, solid rects when invisible, image-size
//! defaults. Public API only.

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

fn bounds(shape: &swf::Shape) -> (i32, i32, i32, i32) {
    let b = &shape.shape_bounds;
    (b.x_min.get(), b.x_max.get(), b.y_min.get(), b.y_max.get())
}

#[test]
fn plain_image_without_size_uses_image_rect() {
    // `createShapeForImage` (`ImageHelper.java:89-93`): unset
    // width/height default to the image size.
    let view = doc("<BitmapImage x=\"10\" y=\"5\" source=\"a.png\"/>");
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("plain view");
    assert_eq!(swf.main.shapes.len(), 1);
    assert_eq!(bounds(&swf.main.shapes[0]), (0, 40, 0, 40));
    assert!(swf.main.groups.is_empty());
    match &swf.main.shapes[0].styles.fill_styles[0] {
        swf::FillStyle::Bitmap { matrix, .. } => {
            assert_eq!(matrix.a.to_f32(), 20.0);
        }
        other => panic!("bitmap fill expected, got {other:?}"),
    }
    let place = &swf.main.placements[0];
    assert_eq!((place.matrix.tx.get(), place.matrix.ty.get()), (200, 100));
}

/// Oversized clip-mode element (`bitmapWithClip`).
fn clip_swf() -> FxgSwf {
    let view = doc(
        "<BitmapImage x=\"10\" y=\"5\" source=\"a.png\" fillMode=\"clip\" width=\"80\" height=\"90\"/>",
    );
    fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("clip view")
}

#[test]
fn clip_mode_oversized_splits_clip_sprite() {
    // `bitmapWithClip` (`FXG2SWFTranscoder.java:195-244`): clip
    // sprite masks the image shape; both ride the leaf context.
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
fn clip_mode_oversized_placements() {
    let swf = clip_swf();
    // Image sprite: clip group (clip-to-2) then image, leaf matrix.
    let img = &swf.main.groups[1].placements;
    assert_eq!(img.len(), 2);
    assert_eq!(img[0].target, FxgTarget::Group(0));
    assert_eq!(img[0].clip_depth, Some(2));
    assert_eq!((img[0].matrix.tx.get(), img[0].matrix.ty.get()), (200, 100));
    assert_eq!(img[1].target, FxgTarget::Shape(1));
    assert_eq!(img[1].matrix.tx.get(), 200);
    // Root: only the image sprite under a fresh identity context.
    let root = &swf.main.placements[0];
    assert_eq!(root.target, FxgTarget::Group(1));
    assert_eq!(root.matrix.tx.get(), 0);
    assert_eq!(root.blend_mode, None);
    // Clip sprite: identity placement, no blend (fresh context).
    let clip_place = &swf.main.groups[0].placements[0];
    assert_eq!(clip_place.matrix.tx.get(), 0);
    assert_eq!(clip_place.blend_mode, None);
}

#[test]
fn clip_mode_oversized_shapes_and_fill() {
    let swf = clip_swf();
    // Clip rect is min(image, node) per axis: the 2x2 image wins.
    assert_eq!(bounds(&swf.main.shapes[0]), (0, 40, 0, 40));
    assert!(matches!(
        &swf.main.shapes[0].styles.fill_styles[0],
        swf::FillStyle::Color(c) if *c == swf::Color { r: 0, g: 0, b: 0, a: 255 }
    ));
    // Image shape carries the node size and the 20x clip-mode matrix.
    assert_eq!(bounds(&swf.main.shapes[1]), (0, 1_600, 0, 1_800));
    match &swf.main.shapes[1].styles.fill_styles[0] {
        swf::FillStyle::Bitmap {
            matrix,
            is_repeating,
            ..
        } => {
            assert!(!is_repeating);
            assert_eq!(matrix.a.to_f32(), 20.0);
        }
        other => panic!("bitmap fill expected, got {other:?}"),
    }
}

#[test]
fn clip_mode_width_only_collapses_height() {
    // `bitmapWithClip` dimension formula (`:215-216`): an unset
    // axis compares false against the image and collapses to NaN,
    // written as 0.
    let view =
        doc("<BitmapImage x=\"10\" y=\"5\" source=\"a.png\" fillMode=\"clip\" width=\"80\"/>");
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("clip view");
    assert_eq!(swf.main.groups.len(), 2, "clip structure present");
    assert_eq!(bounds(&swf.main.shapes[0]), (0, 40, 0, 0));
    // Image shape: unset height defaults to the image height.
    assert_eq!(bounds(&swf.main.shapes[1]), (0, 1_600, 0, 40));
}

#[test]
fn clip_mode_understated_stays_flat() {
    // Node smaller than the image: `bitmapImageNeedsClipping`
    // false (`ImageHelper.java:159-170`), plain clipped fill.
    let view = doc(
        "<BitmapImage x=\"10\" y=\"5\" source=\"a.png\" fillMode=\"clip\" width=\"1\" height=\"1\"/>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("flat view");
    assert!(swf.main.groups.is_empty());
    assert_eq!(swf.main.shapes.len(), 1);
    assert_eq!(bounds(&swf.main.shapes[0]), (0, 20, 0, 20));
    match &swf.main.shapes[0].styles.fill_styles[0] {
        swf::FillStyle::Bitmap { matrix, .. } => assert_eq!(matrix.a.to_f32(), 20.0),
        other => panic!("bitmap fill expected, got {other:?}"),
    }
}

#[test]
fn scale_mode_oversized_scales_matrix_flat() {
    // Scale mode: flat shape, matrix scaled by node/image per axis
    // (`ImageHelper.java:119-127`).
    let view = doc(
        "<BitmapImage x=\"10\" y=\"5\" source=\"a.png\" fillMode=\"scale\" width=\"80\" height=\"90\"/>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("scale view");
    assert!(swf.main.groups.is_empty());
    match &swf.main.shapes[0].styles.fill_styles[0] {
        swf::FillStyle::Bitmap { matrix, .. } => {
            assert_eq!(matrix.a.to_f32(), 800.0);
            assert_eq!(matrix.d.to_f32(), 900.0);
        }
        other => panic!("bitmap fill expected, got {other:?}"),
    }
}

#[test]
fn invisible_image_is_solid_rect_without_bitmap() {
    // `bitmap()` invisible arm (`FXG2SWFTranscoder.java:290-300`):
    // solid rect of the node size, no DefineBits, alpha-0 placement.
    let view = doc(
        "<BitmapImage x=\"10\" y=\"5\" source=\"a.png\" width=\"80\" height=\"90\" visible=\"false\"/>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("invisible view");
    assert!(swf.main.bitmaps.is_empty(), "image never defined");
    assert_eq!(swf.main.shapes.len(), 1);
    assert_eq!(bounds(&swf.main.shapes[0]), (0, 1_600, 0, 1_800));
    assert!(matches!(
        &swf.main.shapes[0].styles.fill_styles[0],
        swf::FillStyle::Color(c) if *c == swf::Color { r: 0, g: 0, b: 0, a: 255 }
    ));
    let place = &swf.main.placements[0];
    let cx = place.color_transform.expect("alpha-0 transform");
    assert_eq!(cx.a_multiply.get(), 0);
}

#[test]
fn invisible_clip_image_uses_min_size() {
    // Invisible + clipping arm (`:301-309`): rect shrinks to the
    // image size per axis.
    let view = doc(
        "<BitmapImage x=\"10\" y=\"5\" source=\"a.png\" fillMode=\"clip\" width=\"80\" height=\"90\" visible=\"false\"/>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("invisible clip view");
    assert!(swf.main.bitmaps.is_empty());
    assert_eq!(bounds(&swf.main.shapes[0]), (0, 40, 0, 40));
}

/// Bitmap under a group-defined scale grid.
fn grid_swf() -> FxgSwf {
    let view = doc(
        "<Group x=\"205\" y=\"0\" scaleGridLeft=\"3\" scaleGridTop=\"3\" scaleGridRight=\"12\" scaleGridBottom=\"12\"><BitmapImage source=\"a.png\" width=\"60\" height=\"70\"/></Group>",
    );
    fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("9-slice view")
}

#[test]
fn group_scale_grid_carries_sprite_grid() {
    // The group sprite carries the grid (`FXG2SWFTranscoder.java:447-452`).
    let swf = grid_swf();
    assert_eq!(swf.main.groups.len(), 1);
    assert_eq!(
        swf.main.groups[0].scaling_grid,
        Some((3.0, 3.0, 12.0, 12.0))
    );
    assert_eq!(swf.main.scaling_grid, None);
    assert_eq!(swf.main.placements[0].target, FxgTarget::Group(0));
}

#[test]
fn group_scale_grid_nine_slices_bitmap() {
    // `create9SlicedShape` (`ImageHelper.java:335-434`) under a
    // group-defined grid.
    let swf = grid_swf();
    let shape = &swf.main.shapes[0];
    assert_eq!(shape.styles.fill_styles.len(), 9);
    for fill in &shape.styles.fill_styles {
        match fill {
            swf::FillStyle::Bitmap {
                id,
                matrix,
                is_smoothed,
                is_repeating,
            } => {
                assert_eq!(*id, 0);
                assert!(!is_smoothed);
                assert!(is_repeating, "FILL_BITS_NOSMOOTH = 0x42");
                assert_eq!(matrix.a.to_f32(), 20.0);
            }
            other => panic!("bitmap fill expected, got {other:?}"),
        }
    }
    // Bounds are the image size (bitmap() passes NaN), records are
    // the fixed 44-record Java stream.
    assert_eq!(bounds(shape), (0, 40, 0, 40));
    assert_eq!(shape.shape.len(), 44);
    match &shape.shape[0] {
        swf::ShapeRecord::StyleChange(data) => {
            let mv = data.move_to.expect("first record moves");
            assert_eq!((mv.x.get(), mv.y.get()), (0, 60), "move to (0, gridTop)");
            assert_eq!(data.fill_style_1, Some(1));
        }
        other => panic!("style change expected, got {other:?}"),
    }
    assert_eq!(swf.main.placements[0].target, FxgTarget::Group(0));
}

#[test]
fn root_scale_grid_tags_sprite_without_nine_slicing() {
    // Root-defined grid: `DefineScalingGrid` on the main sprite
    // only (`FXG2SWFTranscoder.java:171-176`); children get no
    // 9-slice context (proven by both-compiler staging).
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" scaleGridLeft=\"3\" scaleGridTop=\"3\" scaleGridRight=\"12\" scaleGridBottom=\"12\"><BitmapImage x=\"10\" y=\"5\" source=\"a.png\" width=\"60\" height=\"70\"/></Graphic>";
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("root grid view");
    assert_eq!(swf.main.scaling_grid, Some((3.0, 3.0, 12.0, 12.0)));
    assert_eq!(swf.main.shapes.len(), 1);
    assert_eq!(
        swf.main.shapes[0].styles.fill_styles.len(),
        1,
        "plain fill, not 9-sliced"
    );
    assert_eq!(bounds(&swf.main.shapes[0]), (0, 1_200, 0, 1_400));
}

#[test]
fn definition_scale_grid_does_not_nine_slice() {
    // Definition content is a `GroupDefinitionNode`: no parent
    // context/scale grid reaches its children
    // (`GroupDefinitionNode.addChild`), though the group sprite
    // still carries the grid tag data.
    let view = doc(
        "<Library><Definition name=\"P\"><Group scaleGridLeft=\"3\" scaleGridTop=\"3\" scaleGridRight=\"12\" scaleGridBottom=\"12\"><BitmapImage source=\"a.png\" width=\"60\" height=\"70\"/></Group></Definition></Library><P x=\"10\" y=\"5\"/>",
    );
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("definition view");
    assert_eq!(
        swf.main.shapes[0].styles.fill_styles.len(),
        1,
        "plain fill, not 9-sliced"
    );
    assert_eq!(
        swf.main.groups[0].scaling_grid,
        Some((3.0, 3.0, 12.0, 12.0))
    );
}

#[test]
fn v1_repeat_false_clips_bitmap_graphic() {
    // v1 `<BitmapGraphic repeat="false">` oversized:
    // `bitmapImageNeedsClipping` v1 arm clips
    // (`ImageHelper.java:161-166`).
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"1.0\"><BitmapGraphic x=\"10\" y=\"5\" source=\"a.png\" repeat=\"false\" width=\"80\" height=\"90\"/></Graphic>";
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("v1 view");
    assert_eq!(swf.main.groups.len(), 2, "clip structure present");
    assert_eq!(bounds(&swf.main.shapes[0]), (0, 40, 0, 40));
}

#[test]
fn scalex_only_leaf_scale_y_defaults_to_one() {
    // `GraphicContentNode` scaleX/scaleY each default to 1.0
    // (`GraphicContentNode.java:88,91`): a scaleX-only rotated leaf
    // keeps sy=1 in its placement matrix.
    let view = doc(
        "<Rect x=\"10\" y=\"5\" width=\"20\" height=\"20\" scaleX=\"1.5\" rotation=\"20\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect>",
    );
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("scale view");
    let m = &swf.main.placements[0].matrix;
    let (a, d) = (f64::from(m.a.to_f32()), f64::from(m.d.to_f32()));
    assert!((a - 1.4095).abs() < 0.001, "a = 1.5*cos20, got {a}");
    assert!((d - 0.9397).abs() < 0.001, "d = 1.0*cos20, got {d}");
}
