//! Java `TypeHelper` (`com.adobe.internal.fxg.swf.TypeHelper`,
//! `modules/fxgutils/src/java/com/adobe/internal/fxg/swf/TypeHelper.java`)
//! conversion semantics, exercised through the public FXG transcode
//! API (`fxg_to_swf_with_images`). Expected matrix components are the
//! Java `(int)` truncations of `FXGMatrix` doubles
//! (`FXGMatrix.toSWFMatrix`, `types/FXGMatrix.java:195-218`: linear
//! parts × 65536, translations × 20 twips), recomputed from the Java
//! formulas — every case sits on the 100×50 px rect the Java probe
//! builds with `TypeHelper.rect(0, 0, 100, 50)` (twips
//! `(0, 0, 2000, 1000)`), with the probe's node matrix
//! a=1.2 b=0.1 c=-0.1 d=0.9 tx=5 ty=7 and 20×20 image where used.
//!
//! Already covered elsewhere and not re-tested here:
//! `TypeHelper.rect(width, height)` twips (shape-bounds assertions in
//! `fxg_emit`), `cxFormWithAlpha(alpha)` single-arg (leaf `alpha`
//! attribute → alpha multiplier, `fxg_emit`), and the v1 bitmap
//! `repeat` default (`fxg_probe`).

use flex_media::fxg::fxg_to_swf_with_images;

const NS: &str = "http://ns.adobe.com/fxg/2008";
const ENTRIES: &str =
    "<GradientEntry color=\"#FF0000\" ratio=\"0\"/><GradientEntry color=\"#0000FF\" ratio=\"1\"/>";
const NODE_MATRIX: &str = "<Matrix a=\"1.2\" b=\"0.1\" c=\"-0.1\" d=\"0.9\" tx=\"5\" ty=\"7\"/>";

fn png_20x20() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(20, 20, image::Rgba([255, 0, 0, 255]));
    let mut out = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("encode png");
    out
}

fn doc(version: &str, fill: &str) -> String {
    format!(
        "<Graphic xmlns=\"{NS}\" version=\"{version}\"><Rect width=\"100\" height=\"50\"><fill>{fill}</fill></Rect></Graphic>"
    )
}

fn gradient(fill: &str) -> swf::Gradient {
    let swf = fxg_to_swf_with_images(doc("2.0", fill).as_bytes(), 1, &[]).expect("gradient view");
    match &swf.main.shapes[0].styles.fill_styles[0] {
        swf::FillStyle::LinearGradient(g) | swf::FillStyle::FocalGradient { gradient: g, .. } => {
            g.clone()
        }
        other => panic!("gradient fill expected, got {other:?}"),
    }
}

fn bitmap_matrix(version: &str, fill: &str) -> swf::Matrix {
    let images = vec![("a.png".to_string(), png_20x20())];
    let swf =
        fxg_to_swf_with_images(doc(version, fill).as_bytes(), 1, &images).expect("bitmap view");
    // Clipped fills split ahead of the image shape (clip shape first),
    // so find the bitmap fill wherever the image shape landed.
    for shape in &swf.main.shapes {
        for style in &shape.styles.fill_styles {
            if let swf::FillStyle::Bitmap { matrix, .. } = style {
                return *matrix;
            }
        }
    }
    panic!(
        "bitmap fill expected, got {:?}",
        swf.main.shapes[0].styles.fill_styles[0]
    );
}

/// SWF matrix components as raw fixed/twips integers (a, b, c, d, tx, ty).
fn raw(m: &swf::Matrix) -> (i32, i32, i32, i32, i32, i32) {
    (
        m.a.get(),
        m.b.get(),
        m.c.get(),
        m.d.get(),
        m.tx.get(),
        m.ty.get(),
    )
}

#[test]
fn linear_gradient_matrix_node_branch() {
    // `linearGradientMatrix` node-matrix branch (TypeHelper.java:146-153):
    // translate(1638.4/2) then scale(1/1638.4), then concat the node
    // matrix. The 100×50 rect bounds are twips (0, 0, 2000, 1000)
    // (`rect(0, 0, 100, 50)`, TypeHelper.java:57-65).
    let fill = format!("<LinearGradient>{NODE_MATRIX}{ENTRIES}</LinearGradient>");
    let swf = fxg_to_swf_with_images(doc("2.0", &fill).as_bytes(), 1, &[]).expect("gradient view");
    let e = &swf.main.shapes[0].edge_bounds;
    assert_eq!(
        (e.x_min.get(), e.x_max.get(), e.y_min.get(), e.y_max.get()),
        (0, 2000, 0, 1000),
        "rect(0, 0, 100, 50) in twips"
    );
    let g = gradient(&fill);
    assert_eq!(raw(&g.matrix), (48, 4, -4, 36, 111, 150));
}

#[test]
fn linear_gradient_angle_normalization_uses_hypotenuse() {
    // No scaleX, rotation=37 (not a multiple of 90): the angle is
    // normalized into [0, 90] by the 180/mirror rules, then compared
    // against the hypotenuse angle acos(100/sqrt(100²+50²)) ≈ 26.57°;
    // 37° exceeds it, so the height (50) becomes the adjacent side and
    // scaleX = 50/cos(53°) (TypeHelper.java:165-196). No x/y: the
    // gradient centers on the bounds (TypeHelper.java:227-231).
    let g = gradient(&format!(
        "<LinearGradient rotation=\"37\">{ENTRIES}</LinearGradient>"
    ));
    assert_eq!(raw(&g.matrix), (2654, 1999, -39440, 52339, 1000, 500));
}

#[test]
fn linear_gradient_negative_angle_forces_ty_and_clamps_scale() {
    // rotation=-45, x=10, scaleX=1: only x is defined, so ty is forced
    // to 0 (TypeHelper.java:204-208); scaleX=1 is below the |2| floor
    // and clamps to +2 (:215-217) before the twips/gradient-square
    // scaling (:221). Both tx/ty are then defined, so the half-square
    // pre-translation applies (:212-213).
    let g = gradient(&format!(
        "<LinearGradient rotation=\"-45\" x=\"10\" scaleX=\"1\">{ENTRIES}</LinearGradient>"
    ));
    assert_eq!(raw(&g.matrix), (56, -56, 46340, 46340, 11799, 11571));
}

#[test]
fn linear_gradient_half_turn_forces_tx() {
    // rotation=180, y=10: only y is defined, so tx is forced to 0.
    // Unset scaleX at a multiple of 90 uses width when rotation % 180
    // == 0 (TypeHelper.java:197-201), here 100.
    let g = gradient(&format!(
        "<LinearGradient rotation=\"180\" y=\"10\">{ENTRIES}</LinearGradient>"
    ));
    assert_eq!(raw(&g.matrix), (-4000, 0, 0, -65536, -1000, -16184));
}

#[test]
fn linear_gradient_negative_scale_clamps_to_minus_two() {
    // x=2, y=3, scaleX=-1 (rotation unset = 0.0): both offsets defined
    // (half-square pre-translation), scaleX=-1 clamps to -2 keeping
    // the sign (TypeHelper.java:215-217).
    let g = gradient(&format!(
        "<LinearGradient x=\"2\" y=\"3\" scaleX=\"-1\">{ENTRIES}</LinearGradient>"
    ));
    assert_eq!(raw(&g.matrix), (-80, 0, 0, 65536, 20, 16444));
}

#[test]
fn radial_gradient_matrix_node_branch() {
    // `radialGradientMatrix` node-matrix branch (TypeHelper.java:101-110):
    // the node linear part is scaled by 20/32768, then translated by
    // the node tx/ty (unlike the linear branch's concat).
    let g = gradient(&format!(
        "<RadialGradient>{NODE_MATRIX}{ENTRIES}</RadialGradient>"
    ));
    assert_eq!(raw(&g.matrix), (48, 4, -4, 36, 100, 140));
}

#[test]
fn radial_gradient_default_bounds_and_rotation() {
    // No node matrix: w/h are scaleX/scaleY × 20 twips, tx/ty default
    // to the bounds center, rotation applies when nonzero
    // (TypeHelper.java:112-123).
    let g = gradient(&format!(
        "<RadialGradient scaleX=\"20\" scaleY=\"20\" rotation=\"15\">{ENTRIES}</RadialGradient>"
    ));
    assert_eq!(raw(&g.matrix), (772, 207, -207, 772, 1000, 500));
}

#[test]
fn bitmap_fill_matrix_node_branch() {
    // `bitmapFillMatrix` node-matrix branch (TypeHelper.java:250-259):
    // node linear part scaled by 20 (twips per pixel, not divided by
    // the gradient square), then translated by node tx/ty.
    let m = bitmap_matrix(
        "2.0",
        &format!("<BitmapFill source=\"@Embed('a.png')\">{NODE_MATRIX}</BitmapFill>"),
    );
    assert_eq!(raw(&m), (1_572_864, 131_072, -131_072, 1_179_648, 100, 140));
}

#[test]
fn bitmap_fill_scale_mode_normalizes_negative_rotation() {
    // v2 SCALE fillMode, unset scale: scale is
    // pathBounds(twips)/image(px) per axis (2000/20, 1000/20); the
    // negative rotation is normalized into [0, 360) by the += 360 loop
    // (TypeHelper.java:266-288). Unset x/y default to the bounds origin.
    let m = bitmap_matrix(
        "2.0",
        "<BitmapFill source=\"@Embed('a.png')\" fillMode=\"scale\" rotation=\"-30\"/>",
    );
    assert_eq!(raw(&m), (5_675_584, -3_276_800, 1_638_400, 2_837_792, 0, 0));
}

#[test]
fn bitmap_fill_v1_scales_to_path_despite_version_gate() {
    // v1 document: the SCALE branch gate is an identity comparison
    // (`fill.getFileVersion() != FXGVersion.v1_0`, TypeHelper.java:266)
    // that never matches a parsed version (`FXGVersion.newInstance`
    // always allocates, FXGVersion.java:71-74), and the v1-ignored
    // fillMode attribute leaves the SCALE default
    // (BitmapFillNode.java:156-157) — so unset scale is
    // pathBounds(twips)/image(px) per axis (2000/20, 1000/20) and
    // explicit x/y translate. Verified against the reference
    // compiler (v1 `BitmapFill` matrix 1200/49, 1000/50 in
    // `mf-fxg-gradient-matrices` variants).
    let m = bitmap_matrix(
        "1.0",
        "<BitmapFill source=\"@Embed('a.png')\" fillMode=\"clip\" x=\"1\" y=\"2\"/>",
    );
    assert_eq!(raw(&m), (6_553_600, 0, 0, 3_276_800, 20, 40));
}

#[test]
fn gradient_entry_ratio_and_alpha_use_rint_rounding() {
    // `gradientRatio(0.5)` = rint(0.5·255) = 128 (TypeHelper.java:359-362,
    // half-even) and `colorARGB(0x112233, 0.5)` packs alpha
    // rint(0.5·255)=128 over the RGB (:374-380) → 0x80112233.
    let g = gradient(
        "<LinearGradient><GradientEntry color=\"#112233\" ratio=\"0.5\" alpha=\"0.5\"/>\
         <GradientEntry color=\"#0000FF\" ratio=\"1\"/></LinearGradient>",
    );
    let first = &g.records[0];
    assert_eq!(first.ratio, 128);
    assert_eq!(
        (first.color.r, first.color.g, first.color.b, first.color.a),
        (0x11, 0x22, 0x33, 128),
        "colorARGB(0x112233, 0.5) == 0x80112233"
    );
    assert_eq!(g.records[1].ratio, 255);
}

#[test]
fn color_transform_with_all_terms() {
    // `cxFormWithAlpha(1, 1, 1, 1, 5, 5, 5, 5)` (TypeHelper.java:328-350):
    // every multiplier fixed8(1.0)=256 sets hasMult, every offset 5 sets
    // hasAdd; surfaced through the leaf `<colorTransform>` child.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\">\
        <Rect width=\"10\" height=\"10\"><fill><SolidColor color=\"#000000\"/></fill>\
        <colorTransform><ColorTransform alphaMultiplier=\"1\" redMultiplier=\"1\" \
        greenMultiplier=\"1\" blueMultiplier=\"1\" alphaOffset=\"5\" redOffset=\"5\" \
        greenOffset=\"5\" blueOffset=\"5\"/></colorTransform></Rect></Graphic>";
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &[]).expect("cx view");
    let cx = swf.main.placements[0]
        .color_transform
        .expect("explicit transform");
    assert_eq!(cx.a_multiply.get(), 256);
    assert_eq!(cx.r_multiply.get(), 256);
    assert_eq!(cx.g_multiply.get(), 256);
    assert_eq!(cx.b_multiply.get(), 256);
    assert_eq!((cx.a_add, cx.r_add, cx.g_add, cx.b_add), (5, 5, 5, 5));
}
