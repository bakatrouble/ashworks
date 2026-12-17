//! Unit tests for the SVG `fe*` filter loud gate
//! (`flex_media::svg`).
//!
//! Java rasterizes a filtered subtree to a bitmap-fill shape
//! (probed exit 0, `/tmp/opencode/fxgprobe/filter-ref`). The port
//! has no subtree rasterizer, so emission fails loudly naming the
//! missing rule instead of silently emitting unfiltered vectors
//! (the pre-gate behavior).
use flex_media::svg::*;

const FILTERED: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
  <defs><filter id="b"><feGaussianBlur stdDeviation="3"/></filter></defs>
  <rect x="10" y="10" width="50" height="50" fill="#ff0000" filter="url(#b)"/>
</svg>"##;

#[test]
fn resolved_filter_fails_loudly_naming_missing_rasterizer() {
    let err = svg_to_swf(FILTERED.as_bytes(), 1, 1).expect_err("filter must gate");
    assert!(
        err.contains("filter rasterization not implemented") && err.contains("rasterizer"),
        "err: {err}"
    );
    let err = svg_to_swf_with_fonts(FILTERED.as_bytes(), 1, 1, &[], true)
        .expect_err("filter must gate with fonts too");
    assert!(err.contains("filter rasterization"), "err: {err}");
}

#[test]
fn filter_classify_records_gate() {
    let sprite = transcode_svg(FILTERED.as_bytes()).expect("classify parses");
    assert!(
        sprite.gates.iter().any(|g| g.element == "filter"),
        "gates: {:?}",
        sprite.gates
    );
}

#[test]
fn unfiltered_svg_still_emits() {
    const PLAIN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
  <rect x="0" y="0" width="10" height="10" fill="red"/>
</svg>"#;
    let build = svg_to_swf(PLAIN.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.shapes.len(), 1);
}
