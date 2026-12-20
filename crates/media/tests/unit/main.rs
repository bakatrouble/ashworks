//! Unit tests for `flex-media` (public API only; see `src/` for the code).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod embed_dispatch;
mod embed_font_face;
mod embed_resolve;
mod font;
mod font_predicates;
mod fxg;
mod fxg_bitmap_clip;
mod fxg_bitmap_graphic;
mod fxg_blend;
mod fxg_emit;
mod fxg_filters;
mod fxg_filters_clip;
mod fxg_group_grid;
mod fxg_instance_mask;
mod fxg_mask_groups;
mod fxg_mask_leaves;
mod fxg_private;
mod fxg_probe;
mod fxg_text;
mod fxg_text_filters;
mod fxg_text_img;
mod fxg_text_ws;
mod fxg_values;
mod image;
mod mp3;
mod name_hash;
mod pbj;
mod probe_as3type;
mod probe_bigres;
mod probe_fxg_exception;
mod probe_graphics;
mod probe_jpeg;
mod probe_longtail;
mod probe_miscres;
mod probe_resid;
mod probe_sweep;
mod probe_swfmodel;
mod probe_typehelper;
mod probe_webtier;
mod svg;
mod svg_clip_mask;
mod svg_filter_gate;
mod svg_gradient;
mod svg_gradient_review;
mod svg_nested;
mod svg_pattern;
mod svg_unresolved_refs;
mod svg_webp;
mod swf_symbol;
mod transcoder;

mod svg_text_font;

/// Package dir at run time (`CARGO_MANIFEST_DIR` is set by cargo
/// test/nextest for the test binary; never bake it at compile time,
/// so reflink-copied target dirs reuse binaries without stale
/// checkout paths). Fallback for direct binary execution: nearest
/// cwd ancestor holding a `Cargo.toml`.
pub(crate) fn manifest_dir() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        return std::path::PathBuf::from(dir);
    }
    let mut dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    loop {
        if dir.join("Cargo.toml").is_file() {
            return dir;
        }
        assert!(
            dir.pop(),
            "CARGO_MANIFEST_DIR unset and no Cargo.toml above cwd; run via cargo test/nextest"
        );
    }
}
