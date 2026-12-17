//! Unit tests for nested SVG `<image>` inlining (`flex_media::svg`).
//!
//! Java rules probed both-compiler (FLEX-31, dumps in
//! `/tmp/opencode/fxgprobe/nest*`): inner SVG vectorizes into the
//! same graphics. With an inner viewBox, the viewBox fits the
//! image rect per `preserveAspectRatio`; without one, content
//! anchors at rect x/y at scale 1.0 (no viewport scaling, no
//! letterbox alignment). Placements below are the swfdump values.
use flex_media::svg::*;

/// Inner 30×30, no viewBox: green rect + red circle.
const INNER_NOVB_B64: &str = "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIzMCIgaGVpZ2h0PSIzMCI+PHJlY3Qgd2lkdGg9IjMwIiBoZWlnaHQ9IjMwIiBmaWxsPSIjMDBmZjAwIi8+PGNpcmNsZSBjeD0iMTUiIGN5PSIxNSIgcj0iMTAiIGZpbGw9IiNmZjAwMDAiLz48L3N2Zz4=";
/// Inner viewBox 30×30, single green rect.
const INNER_VB_B64: &str = "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAzMCAzMCIgd2lkdGg9IjMwIiBoZWlnaHQ9IjMwIj48cmVjdCB3aWR0aD0iMzAiIGhlaWdodD0iMzAiIGZpbGw9IiMwMGZmMDAiLz48L3N2Zz4=";
/// Inner gradient `id="g"` (red→blue) filling a rect.
const INNER_GRAD_B64: &str = "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIzMCIgaGVpZ2h0PSIzMCI+PGRlZnM+PGxpbmVhckdyYWRpZW50IGlkPSJnIj48c3RvcCBvZmZzZXQ9IjAiIHN0b3AtY29sb3I9InJlZCIvPjxzdG9wIG9mZnNldD0iMSIgc3RvcC1jb2xvcj0iYmx1ZSIvPjwvbGluZWFyR3JhZGllbnQ+PC9kZWZzPjxyZWN0IHdpZHRoPSIzMCIgaGVpZ2h0PSIzMCIgZmlsbD0idXJsKCNnKSIvPjwvc3ZnPg==";

fn nested(inner_b64: &str, img_attrs: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100" height="100">
  <image xlink:href="data:image/svg+xml;base64,{inner_b64}" {img_attrs}/>
</svg>"#
    )
}

fn fixed(v: swf::Fixed16) -> i32 {
    v.get()
}

#[test]
fn nested_no_viewbox_places_at_xy_scale_one() {
    // Java: s1,1 t200,400 (10px,20px twips), shapes 600x600 + circle.
    let svg = nested(INNER_NOVB_B64, r#"x="10" y="20" width="50" height="50""#);
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("nested emits");
    assert_eq!(build.shapes.len(), 2, "gates: {:?}", build.gates);
    assert_eq!(build.placements.len(), 2);
    for p in &build.placements {
        assert_eq!(fixed(p.matrix.a), 65536);
        assert_eq!(fixed(p.matrix.d), 65536);
        assert_eq!(p.matrix.tx.get(), 200);
        assert_eq!(p.matrix.ty.get(), 400);
    }
    assert_eq!(build.shapes[0].shape_bounds.x_max.get(), 600);
    assert_eq!(build.shapes[0].shape_bounds.y_max.get(), 600);
}

#[test]
fn nested_no_viewbox_letterbox_not_aligned() {
    // Java probe F: 60x30 rect, default meet — still t200,400 s1.
    let svg = nested(INNER_NOVB_B64, r#"x="10" y="20" width="60" height="30""#);
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("nested emits");
    assert_eq!(build.placements[0].matrix.tx.get(), 200);
    assert_eq!(build.placements[0].matrix.ty.get(), 400);
    assert_eq!(fixed(build.placements[0].matrix.a), 65536);
}

#[test]
fn nested_viewbox_fits_rect_scale() {
    // Java probe A: s1.6666718 t200,400 for 50x50 rect over 30 viewBox.
    let svg = nested(INNER_VB_B64, r#"x="10" y="20" width="50" height="50""#);
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("nested emits");
    assert_eq!(build.placements.len(), 1);
    let m = &build.placements[0].matrix;
    assert_eq!(fixed(m.a), 109_227); // 50/30 in Fixed16
    assert_eq!(fixed(m.d), 109_227);
    assert_eq!(m.tx.get(), 200);
    assert_eq!(m.ty.get(), 400);
}

#[test]
fn nested_viewbox_none_aspect_nonuniform() {
    // Java probe C: preserveAspectRatio="none" 60x30 → s2,1.
    let svg = nested(
        INNER_VB_B64,
        r#"x="10" y="20" width="60" height="30" preserveAspectRatio="none""#,
    );
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("nested emits");
    let m = &build.placements[0].matrix;
    assert_eq!(fixed(m.a), 2 * 65536);
    assert_eq!(fixed(m.d), 65536);
    assert_eq!(m.tx.get(), 200);
    assert_eq!(m.ty.get(), 400);
}

#[test]
fn nested_classify_inline_no_gate() {
    let svg = nested(INNER_NOVB_B64, r#"x="10" y="20" width="50" height="50""#);
    let sprite = transcode_svg(svg.as_bytes()).expect("classify parses");
    assert!(
        !sprite.gates.iter().any(|g| g.element == "nested svg image"),
        "gates: {:?}",
        sprite.gates
    );
    assert_eq!(sprite.shapes.len(), 2);
}

#[test]
fn nested_inner_ids_do_not_collide_with_outer() {
    // Outer defines its own `id="g"` (solid paint server = the leaf
    // rect below uses url(#g) too); the inner rect must keep the
    // inner red→blue gradient after prefixing.
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100" height="100">
  <defs><linearGradient id="g"><stop offset="0" stop-color="black"/><stop offset="1" stop-color="white"/></linearGradient></defs>
  <rect x="60" y="0" width="10" height="10" fill="url(#g)"/>
  <image xlink:href="data:image/svg+xml;base64,{INNER_GRAD_B64}" x="0" y="0" width="30" height="30"/>
</svg>"#
    );
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("nested emits");
    // shapes: outer gradient rect, inner gradient rect.
    assert_eq!(build.shapes.len(), 2, "gates: {:?}", build.gates);
    let inner_fill = &build.shapes[1].styles.fill_styles[0];
    let swf::FillStyle::LinearGradient(grad) = inner_fill else {
        panic!("inner fill must stay a gradient: {inner_fill:?}");
    };
    let first = &grad.records[0].color;
    let last = &grad.records[grad.records.len() - 1].color;
    assert_eq!((first.r, first.g, first.b), (255, 0, 0), "inner stops win");
    assert_eq!((last.r, last.g, last.b), (0, 0, 255));
}
