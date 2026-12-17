//! Unit tests for unresolved SVG paint/filter `url(#id)` references
//! (`flex_media::svg` + embed-check diagnostics).
//!
//! Java rule (probed exit 2 against the reference SDK for both
//! fill and filter): Batik's bridge fails the transcode with
//! `Cannot find the referenced element: "#<id>" specified on the
//! element <tag>`, wrapped as `exception during transcoding: null`
//! with the enclosed-exception block. Generalizes the Dec-14
//! clip/mask scan to fill/stroke/filter (probes
//! `/tmp/opencode/fxgprobe/{fillref,filterref}`).
use flex_media::svg::*;
use flex_media::{EmbedMeta, check_embed};
use std::path::PathBuf;

fn bridge_err(id: &str, tag: &str) -> String {
    format!(
        "Cannot find the referenced element: \"#{id}\" specified on the element <{tag}> \
         - may be a problem of 'id'"
    )
}

#[test]
fn unresolved_fill_ref_fails_bridge_error() {
    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
  <rect width="50" height="50" fill="url(#nope)"/>
</svg>"#;
    let err = svg_to_swf(SVG.as_bytes(), 1, 1).expect_err("unresolved fill must fail");
    assert_eq!(err, bridge_err("nope", "rect"));
}

#[test]
fn unresolved_stroke_ref_fails_bridge_error() {
    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
  <rect width="50" height="50" fill="red" stroke="url(#nope)" stroke-width="2"/>
</svg>"#;
    let err = svg_to_swf_with_fonts(SVG.as_bytes(), 1, 1, &[], true)
        .expect_err("unresolved stroke must fail");
    assert_eq!(err, bridge_err("nope", "rect"));
}

#[test]
fn unresolved_filter_ref_is_bridge_error_not_raster_gate() {
    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
  <rect width="50" height="50" fill="#ff0000" filter="url(#nope)"/>
</svg>"##;
    let err = svg_to_swf(SVG.as_bytes(), 1, 1).expect_err("unresolved filter must fail");
    assert_eq!(err, bridge_err("nope", "rect"));
    assert!(!err.contains("rasterization"), "err: {err}");
}

#[test]
fn unresolved_style_fill_ref_fails_bridge_error() {
    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
  <rect width="50" height="50" style="fill:url(#nope)"/>
</svg>"#;
    let err = svg_to_swf(SVG.as_bytes(), 1, 1).expect_err("unresolved style fill must fail");
    assert_eq!(err, bridge_err("nope", "rect"));
}

#[test]
fn unresolved_fill_fallback_ref_still_fails() {
    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
  <rect width="50" height="50" fill="url(#nope) red"/>
</svg>"#;
    let err = svg_to_swf(SVG.as_bytes(), 1, 1).expect_err("fallback fill ref must fail");
    assert_eq!(err, bridge_err("nope", "rect"));
}

#[test]
fn resolved_fill_ref_still_emits() {
    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
  <defs><linearGradient id="g"><stop offset="0" stop-color="white"/><stop offset="1" stop-color="black"/></linearGradient></defs>
  <rect width="50" height="50" fill="url(#g)"/>
</svg>"#;
    let build = svg_to_swf(SVG.as_bytes(), 1, 1).expect("resolved fill emits");
    assert_eq!(build.shapes.len(), 1);
}

#[test]
fn unresolved_fill_embed_check_fault() {
    let dir = TempDir::new("fillref");
    std::fs::write(
        dir.0.join("x.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect width="50" height="50" fill="url(#nope)"/></svg>"#,
    )
    .expect("svg fixture");
    let meta = EmbedMeta {
        line: 1,
        col: 75,
        args: vec![("source".to_string(), "x.svg".to_string())],
        positional: vec![],
    };
    let diags = check_embed(&dir.0, &meta, &|_| false);
    let messages: Vec<&str> = diags.iter().map(|d| d.message.as_str()).collect();
    assert!(
        messages
            .iter()
            .any(|m| m.contains("exception during transcoding: null")
                && m.contains("Cannot find the referenced element:")
                && m.contains("x.svg#nope\"")
                && m.contains("specified on the element <rect>")),
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|m| m.starts_with("Unable to transcode ")),
        "{messages:?}"
    );
}

struct TempDir(PathBuf);
impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "flex-media-svg-unresolved-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        Self(dir)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
