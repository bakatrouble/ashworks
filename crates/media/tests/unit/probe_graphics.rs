//! Java graphics-builder adaptations (public API only):
//!
//! * `ShapeBuilder.straight`/`close` zero-length suppression and
//!   `RectBuilder` twip bounds (`flash/swf/builder/types/ShapeBuilder.java:232-235,296-299`,
//!   `RectBuilder.java:36-46`) through the SVG lowering in `svg/shape.rs`;
//! * `MatrixBuilder` component conversion (`MatrixBuilder.java:37-66`:
//!   scale/shear fixed-16 with the shear fields flipped, translate in
//!   twips) and `GraphicContext.transform` concatenation
//!   (`GraphicContext.java:413-425`) through SVG placement matrices;
//! * `GraphicContext` defaults (black paint, unit stroke,
//!   `GraphicContext.java:508-528`) and `LineStyleBuilder` (only a
//!   `Color` paint and `rint(width * 20)` survive,
//!   `LineStyleBuilder.java:41-52`) through the SVG paint port;
//! * `SpriteGraphics2D.drawJPEG` verbatim JPEG payload
//!   (`SpriteGraphics2D.java:301-333`);
//! * the 96-dpi pixel-to-millimeter UA default and scripts-off static
//!   pipeline (`SpriteTranscoder.java:73-81,275-286,439-450`);
//! * `ShapeHelper.straightEdge` dominant-axis splitting at the SWF edge
//!   limit (`fxgutils/.../ShapeHelper.java:423-485`) through FXG `Rect`.
//!
//! Curve subdivision, the fixed four-quadratic cubic approximation and
//! the eight-record gradient cap are already covered by the `probe_bigres`
//! and `fxg_emit` suites and are not duplicated here.

use flex_media::fxg::*;
use flex_media::svg::*;

fn straights(shape: &swf::Shape) -> Vec<(i32, i32)> {
    shape
        .shape
        .iter()
        .filter_map(|r| match r {
            swf::ShapeRecord::StraightEdge { delta } => Some((delta.dx.get(), delta.dy.get())),
            _ => None,
        })
        .collect()
}

fn style_changes(shape: &swf::Shape) -> Vec<&swf::StyleChangeData> {
    shape
        .shape
        .iter()
        .filter_map(|r| match r {
            swf::ShapeRecord::StyleChange(s) => Some(s.as_ref()),
            _ => None,
        })
        .collect()
}

#[test]
fn zero_length_straights_and_close_emit_no_edge_records() {
    // `ShapeBuilder.straight` returns early on a zero twip delta
    // (`ShapeBuilder.java:232-235`) and `close` does the same when the
    // pen already sits on the move point (`:296-299`): the probe's
    // duplicate points and redundant close add no records.
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="30" height="20"><path d="M0 0 L10 10 L10 10 L20 0 L20 0 Z" fill="red"/></svg>"#;
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.shapes.len(), 1);
    let shape = &build.shapes[0];
    assert_eq!(style_changes(shape).len(), 1);
    assert_eq!(
        straights(shape),
        vec![(200, 200), (200, -200), (-400, 0)],
        "zero-length line and zero-length close must not emit edges"
    );
}

#[test]
fn rect_bounds_match_rect_builder_twips() {
    // `RectBuilder.build` (`RectBuilder.java:40-43`): min/max corners
    // scaled by `TWIPS_PER_PIXEL` with `Math.rint`. The (-1,-2,30,40)
    // rectangle therefore bounds (-20,-40)..(580,760) twips.
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="50"><rect x="-1" y="-2" width="30" height="40" fill="blue"/></svg>"#;
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    let shape = &build.shapes[0];
    for bounds in [&shape.shape_bounds, &shape.edge_bounds] {
        assert_eq!(
            (
                bounds.x_min.get(),
                bounds.y_min.get(),
                bounds.x_max.get(),
                bounds.y_max.get()
            ),
            (-20, -40, 580, 760)
        );
    }
    let first = style_changes(shape)[0];
    assert_eq!(
        first.move_to,
        Some(swf::Point::new(swf::Twips::new(-20), swf::Twips::new(-40)))
    );
}

#[test]
fn placement_matrix_components_match_matrix_builder() {
    // `MatrixBuilder.build` (`MatrixBuilder.java:40-55`): scaleX/scaleY
    // and the (deliberately flipped) shearY/shearX land in fixed-16 via
    // `rint(value * 65536)`; a 30-degree rotation therefore carries
    // a=d=cos30, b=sin30, c=-sin30 in raw bits.
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><g transform="rotate(30)"><rect width="10" height="10" fill="red"/></g></svg>"#;
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    let m = &build.placements[0].matrix;
    assert_eq!(
        (m.a.get(), m.b.get(), m.c.get(), m.d.get()),
        (56756, 32768, -32768, 56756)
    );
    assert_eq!((m.tx.get(), m.ty.get()), (0, 0));

    // Pure shear: `rotateSkew0` takes shearY and `rotateSkew1` takes
    // shearX (the flipped assignment at `MatrixBuilder.java:45-46`), so
    // skewX(20) lands entirely in `c` with tan(20deg) in fixed-16.
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><g transform="skewX(20)"><rect width="10" height="10" fill="red"/></g></svg>"#;
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    let m = &build.placements[0].matrix;
    assert_eq!(
        (m.a.get(), m.b.get(), m.c.get(), m.d.get()),
        (65536, 0, 23853, 65536)
    );
}

#[test]
fn nested_transforms_concatenate_outer_first() {
    // `GraphicContext.transform` concatenates the new transform onto
    // the current one (`GraphicContext.java:413-420`), so a nested
    // translate-then-rotate group places with matrix T * R: the
    // rotation components stay axis-aligned and the translation is
    // not rotated.
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><g transform="translate(10 5)"><g transform="rotate(90)"><rect width="10" height="10" fill="red"/></g></g></svg>"#;
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    let m = &build.placements[0].matrix;
    assert_eq!(
        (m.a.get(), m.b.get(), m.c.get(), m.d.get()),
        (0, 65536, -65536, 0)
    );
    assert_eq!((m.tx.get(), m.ty.get()), (200, 100));
}

#[test]
fn default_paint_is_black_and_default_stroke_is_one_pixel() {
    // `GraphicContext` field defaults (`GraphicContext.java:522-526`):
    // paint is `Color.black` and the stroke is a bare `BasicStroke`
    // (unit width), so an unpainted rect fills opaque black and an
    // unstroked-width path strokes at 20 twips.
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><rect width="10" height="10"/><path d="M0 0 L10 10" fill="none" stroke="blue"/></svg>"#;
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.shapes.len(), 2);
    assert_eq!(
        build.shapes[0].styles.fill_styles,
        vec![swf::FillStyle::Color(swf::Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255
        })]
    );
    let line = &build.shapes[1].styles.line_styles[0];
    assert_eq!(line.width().get(), 20, "unit stroke width in twips");
    assert_eq!(
        line.fill_style(),
        &swf::FillStyle::Color(swf::Color {
            r: 0,
            g: 0,
            b: 255,
            a: 255
        })
    );
}

#[test]
fn line_style_keeps_only_color_and_rint_width() {
    // `LineStyleBuilder.build` (`LineStyleBuilder.java:41-52`) reads
    // only the paint-as-`Color` and `rint(lineWidth * 20)`; caps,
    // joins, dash array and dash phase of the `BasicStroke` are
    // dropped. A 3px dashed round-cap/round-join stroke therefore
    // emits a plain 60-twip line style. (Gradient strokes diverging
    // from this rule are covered by the `svg` suite.)
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><path d="M0 0 L30 30" fill="none" stroke="red" stroke-width="3" stroke-dasharray="2 1" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.shapes.len(), 1);
    let line = &build.shapes[0].styles.line_styles[0];
    assert_eq!(line.width().get(), 60);
    assert_eq!(
        line.fill_style(),
        &swf::FillStyle::Color(swf::Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255
        })
    );
}

#[test]
fn absolute_units_convert_at_the_96dpi_pixel_to_mm_default() {
    // The transcoder user agent's `getPixelToMM` falls back to
    // 0.26458333... mm/px (`SpriteTranscoder.java:275-286`): 96 px per
    // inch. 25.4mm is exactly one inch (1920 twips of width) and 72pt
    // is one inch of sprite height; 100mm of canvas is 377.95px,
    // 7559 twips after rounding.
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="72pt"><rect width="25.4mm" height="10" fill="red"/></svg>"#;
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.width_twips, 7559);
    assert_eq!(build.height_twips, 1920);
    assert_eq!(build.shapes[0].shape_bounds.x_max.get(), 1920);
}

#[test]
fn script_elements_are_inert_in_the_static_pipeline() {
    // The constructor sets `KEY_EXECUTE_ONLOAD = false`
    // (`SpriteTranscoder.java:79`) and the user agent's
    // `checkLoadScript`/`checkLoadExternalResource` never throw
    // (`:480-491`): script subtrees produce no shapes and no gates,
    // for allowed and disallowed types alike (`getScriptSecurity`
    // returns `NoLoadScriptSecurity` off-list, `:506-516`).
    for ty in ["text/ecmascript", "text/bogus"] {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><script type="{ty}">var x = 1;</script><rect width="10" height="10" fill="red"/></svg>"#
        );
        let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
        assert_eq!(build.shapes.len(), 1, "script type {ty} must add no shape");
        assert!(build.gates.is_empty(), "gates: {:?}", build.gates);
        assert_eq!(build.placements.len(), 1);
    }
}

#[test]
fn embedded_jpeg_passes_through_verbatim() {
    // `SpriteGraphics2D.drawJPEG` (`SpriteGraphics2D.java:301-320`)
    // wraps the stream bytes in a `DefineBitsJPEG2` unchanged behind
    // a bitmap-fill image shape.
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="data:image/jpeg;base64,/9j/4AAQSkZJRgABAQEASABIAAD/2wBDAP//////////////////////////////////////////////////////////////////////////////////////2wBDAf//////////////////////////////////////////////////////////////////////////////////////wAARCAABAAEDASIAAhEBAxEB/8QAFAABAAAAAAAAAAAAAAAAAAAACf/EABQQAQAAAAAAAAAAAAAAAAAAAAD/xAAUAQEAAAAAAAAAAAAAAAAAAAAA/8QAFBEBAAAAAAAAAAAAAAAAAAAAAP/aAAwDAQACEQMRAD8AvwH/2Q==" width="1" height="1"/></svg>"#;
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.rasters.len(), 1);
    let raster = &build.rasters[0];
    assert!(raster.is_jpeg);
    assert_eq!((raster.width, raster.height), (1, 1));
    assert_eq!(raster.bytes.len(), 283);
    assert_eq!(&raster.bytes[..2], &[0xff, 0xd8], "JPEG SOI marker");
    assert_eq!(
        &raster.bytes[raster.bytes.len() - 2..],
        &[0xff, 0xd9],
        "JPEG EOI"
    );
    assert_eq!(build.shapes.len(), 1);
    match &build.shapes[0].styles.fill_styles[0] {
        swf::FillStyle::Bitmap { id, .. } => assert_eq!(*id, 1),
        other => panic!("bitmap fill expected, got {other:?}"),
    }
}

#[test]
fn fxg_huge_rect_edge_splits_at_the_edge_record_limit() {
    // `ShapeHelper.straightEdge` (`ShapeHelper.java:435-482`): an edge
    // whose dominant delta exceeds 65535 twips splits into
    // `dominant / 65535 + 1` equal segments, the last absorbing the
    // remainder. A 10000px (200000-twip) rect edge therefore lands as
    // four 50000-twip records on each long side.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect width=\"10000\" height=\"10\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect></Graphic>";
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("rect view");
    let shape = &swf.main.shapes[0];
    let edges = straights(shape);
    assert_eq!(edges.len(), 10);
    assert!(
        edges
            .iter()
            .all(|(dx, dy)| dx.abs() <= 65_535 && dy.abs() <= 65_535),
        "every delta fits the edge limit: {edges:?}"
    );
    assert_eq!(&edges[..4], &[(50000, 0); 4], "top edge split");
    assert_eq!(&edges[5..9], &[(-50000, 0); 4], "bottom edge split");
    let (mut sx, mut sy) = (0, 0);
    for (dx, dy) in &edges {
        sx += dx;
        sy += dy;
    }
    assert_eq!((sx, sy), (0, 0), "closed rect displacement");
}
