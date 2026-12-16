//! Unit tests for SVG clipPath/mask/blend-mode handling
//! (`flex_media::svg`, public API only).
//!
//! Java rules (probe-verified against the reference SDK):
//! - Vector shapes ignore the clip entirely
//!   (`SpriteGraphics2D.defineShape`, `SpriteGraphics2D.java:145-191`,
//!   never consults `GraphicContext.clip`).
//! - Opacity and clipPath groups paint on a cloned graphics context
//!   whose depth counter restarts at 1 (clone ctor does not copy
//!   `depth`, `SpriteGraphics2D.java:95-100`); the main counter is
//!   untouched by clone-drawn placements.
//! - A rendered (non-empty) mask fails the transcode with
//!   `Invalid image layout`; an empty mask is ignored.
//! - Unresolved clip/mask `url(#id)` references fail with Batik's
//!   `Cannot find the referenced element` bridge error.
//! - Blend modes are ignored on the defineShape path (no gate).
use flex_media::svg::*;

const CLIPPED: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
  <defs><clipPath id="cp"><rect x="10" y="10" width="30" height="20"/></clipPath></defs>
  <g clip-path="url(#cp)"><rect x="0" y="0" width="100" height="100" fill="red"/></g>
</svg>"#;

const MASKED: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
  <defs><mask id="m"><rect x="10" y="10" width="30" height="20" fill="white"/></mask></defs>
  <g mask="url(#m)"><rect x="0" y="0" width="100" height="100" fill="red"/></g>
</svg>"#;

#[test]
fn clip_ignored_emits_unclipped_shape() {
    let build = svg_to_swf(CLIPPED.as_bytes(), 1, 1).expect("emit");
    assert!(build.gates.is_empty(), "gates: {:?}", build.gates);
    // Java emits the content shape alone, at full extent, no clip layer.
    assert_eq!(build.shapes.len(), 1);
    assert_eq!(build.placements.len(), 1);
    assert_eq!(build.placements[0].clip_depth, None);
    assert_eq!(build.placements[0].depth, 1);
    assert_eq!(build.shapes[0].shape_bounds.x_max.get(), 2000);
    assert_eq!(build.shapes[0].shape_bounds.y_max.get(), 2000);
}

#[test]
fn clip_group_depth_restarts_at_one() {
    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
  <defs><clipPath id="cp"><rect x="0" y="0" width="5" height="10"/></clipPath></defs>
  <rect x="0" y="0" width="3" height="10" fill="blue"/>
  <g clip-path="url(#cp)"><rect x="0" y="0" width="10" height="10" fill="red"/></g>
  <rect x="6" y="0" width="4" height="10" fill="green"/>
</svg>"#;
    let build = svg_to_swf(SVG.as_bytes(), 1, 1).expect("emit");
    let depths: Vec<u16> = build.placements.iter().map(|p| p.depth).collect();
    assert_eq!(depths, vec![1, 1, 2]);
    assert!(build.placements.iter().all(|p| p.clip_depth.is_none()));
}

#[test]
fn opacity_raster_depth_restarts_at_one() {
    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
  <rect x="0" y="0" width="3" height="10" fill="blue"/>
  <g opacity="0.5"><rect x="3" y="0" width="3" height="10" fill="red"/></g>
  <rect x="6" y="0" width="4" height="10" fill="green"/>
</svg>"#;
    let build = svg_to_swf(SVG.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.rasters.len(), 1);
    let depths: Vec<u16> = build.placements.iter().map(|p| p.depth).collect();
    assert_eq!(depths, vec![1, 1, 2]);
}

#[test]
fn two_opacity_groups_both_place_at_depth_one() {
    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
  <g opacity="0.5"><rect x="0" y="0" width="5" height="10" fill="red"/></g>
  <g opacity="0.5"><rect x="5" y="0" width="5" height="10" fill="blue"/></g>
</svg>"#;
    let build = svg_to_swf(SVG.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.rasters.len(), 2);
    let depths: Vec<u16> = build.placements.iter().map(|p| p.depth).collect();
    assert_eq!(depths, vec![1, 1]);
}

#[test]
fn nested_clone_depths_restore_outer_counter() {
    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
  <defs><clipPath id="cp"><rect x="0" y="0" width="10" height="10"/></clipPath></defs>
  <rect x="0" y="0" width="3" height="10" fill="blue"/>
  <g clip-path="url(#cp)"><rect x="0" y="0" width="3" height="10" fill="red"/><g opacity="0.5"><rect x="3" y="0" width="3" height="10" fill="green"/></g><rect x="6" y="0" width="4" height="10" fill="yellow"/></g>
</svg>"#;
    let build = svg_to_swf(SVG.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.rasters.len(), 1);
    let depths: Vec<u16> = build.placements.iter().map(|p| p.depth).collect();
    // blue=1 (main), red=1 (clip clone), green raster=1 (inner clone),
    // yellow=2 (outer clone counter resumes, inner clone discarded).
    assert_eq!(depths, vec![1, 1, 1, 2]);
}

#[test]
fn rendered_mask_fails_invalid_image_layout() {
    let err = svg_to_swf(MASKED.as_bytes(), 1, 1).expect_err("mask must fail");
    assert_eq!(err, "Invalid image layout");
    let err = svg_to_swf_with_fonts(MASKED.as_bytes(), 1, 1, &[], true)
        .expect_err("mask must fail with fonts too");
    assert_eq!(err, "Invalid image layout");
}

#[test]
fn empty_mask_is_ignored() {
    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
  <defs><mask id="m"></mask></defs>
  <g mask="url(#m)"><rect x="0" y="0" width="10" height="10" fill="red"/></g>
</svg>"#;
    let build = svg_to_swf(SVG.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.shapes.len(), 1, "build: {build:?}");
    assert_eq!(
        build.shapes[0].styles.fill_styles,
        vec![swf::FillStyle::Color(swf::Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255
        })]
    );
}

#[test]
fn unresolved_clip_and_mask_refs_fail() {
    const CLIP_UNDEF: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
  <rect x="0" y="0" width="10" height="10" fill="red" clip-path="url(#missing)"/>
</svg>"#;
    const MASK_UNDEF: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
  <rect x="0" y="0" width="10" height="10" fill="red" mask="url(#missing)"/>
</svg>"#;
    let err = svg_to_swf(CLIP_UNDEF.as_bytes(), 1, 1).expect_err("undef clip must fail");
    assert!(err.contains("Cannot find the referenced element"), "{err}");
    assert!(err.contains("#missing"), "{err}");
    assert!(err.contains("<rect>"), "{err}");

    let err = svg_to_swf(MASK_UNDEF.as_bytes(), 1, 1).expect_err("undef mask must fail");
    assert!(err.contains("Cannot find the referenced element"), "{err}");

    // A defined reference still resolves fine.
    let ok = svg_to_swf(CLIPPED.as_bytes(), 1, 1).expect("defined clip resolves");
    assert_eq!(ok.shapes.len(), 1);
}

#[test]
fn blend_modes_classify_without_gate() {
    const BLEND: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
  <rect x="0" y="0" width="10" height="10" fill="blue"/>
  <g style="mix-blend-mode:multiply"><rect x="0" y="0" width="10" height="10" fill="red"/></g>
</svg>"#;
    const BLEND_OPACITY: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
  <rect x="0" y="0" width="10" height="10" fill="blue"/>
  <g opacity="0.5" style="mix-blend-mode:overlay"><rect x="0" y="0" width="10" height="10" fill="red"/></g>
</svg>"#;
    let s = transcode_svg(BLEND.as_bytes()).expect("parse");
    assert!(s.gates.is_empty(), "blend must not gate: {:?}", s.gates);

    let s = transcode_svg(BLEND_OPACITY.as_bytes()).expect("parse");
    assert!(
        s.gates.is_empty(),
        "opacity+blend must not gate: {:?}",
        s.gates
    );
    // Emission ignores blend identically on both sides (probed dump parity).
    let build = svg_to_swf(BLEND.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.shapes.len(), 2);
    assert!(build.gates.is_empty(), "gates: {:?}", build.gates);
}

#[test]
fn clip_applies_inside_opacity_raster() {
    // The clip set on the buffered-image graphics applies inside the
    // offscreen raster: bitmap is sized to clip∩content (5x10 px here).
    use std::io::Read as _;
    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
  <defs><clipPath id="cp"><rect x="0" y="0" width="5" height="10"/></clipPath></defs>
  <g opacity="0.5" clip-path="url(#cp)"><rect x="0" y="0" width="10" height="10" fill="red"/></g>
</svg>"#;
    let build = svg_to_swf(SVG.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.rasters.len(), 1);
    let raster = &build.rasters[0];
    assert_eq!((raster.width, raster.height), (5, 10));
    assert_eq!(build.placements.len(), 1);
    assert_eq!(build.placements[0].depth, 1);
    // Decompressed pixels: fully opaque red across the clipped strip.
    let mut dec = flate2::read::ZlibDecoder::new(&raster.data[..]);
    let mut argb = Vec::new();
    dec.read_to_end(&mut argb).expect("zlib");
    assert_eq!(argb.len(), 5 * 10 * 4);
    assert!(
        argb.as_chunks::<4>()
            .0
            .iter()
            .all(|px| px == &[255, 255, 0, 0])
    );
}
