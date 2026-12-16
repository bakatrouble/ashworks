//! Unit tests for `flex-media` (public API only; see `src/` for the code).

#![allow(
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
mod fxg_emit;
mod fxg_private;
mod fxg_probe;
mod fxg_text;
mod fxg_text_img;
mod fxg_text_ws;
mod fxg_values;
mod image;
mod java_hash;
mod mp3;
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
mod stub;
mod svg;
mod svg_clip_mask;
mod svg_gradient;
mod svg_gradient_review;
mod svg_pattern;
mod swf_symbol;
mod transcoder;
mod xfl;
mod xfl_adjust;
mod xfl_auto_morph;
mod xfl_bevel;
mod xfl_bitmap;
mod xfl_bitmap_pkg;
mod xfl_blend_pkg;
mod xfl_button;
mod xfl_button_filter;
mod xfl_button_sound_pkg;
mod xfl_cache;
mod xfl_component;
mod xfl_conv_disp;
mod xfl_cubics_pkg;
mod xfl_depth;
mod xfl_document_timeline;
mod xfl_filter;
mod xfl_glow_blur;
mod xfl_grad_filters;
mod xfl_gradient;
mod xfl_gradient_morph;
mod xfl_graphic;
mod xfl_hint_group;
mod xfl_hint_morph;
mod xfl_hint_multi;
mod xfl_matrix_morph;
mod xfl_merge;
mod xfl_motion_object;
mod xfl_prim_pkg;
mod xfl_publish;
mod xfl_registration;
mod xfl_robust;
mod xfl_rotate_tween;
mod xfl_scripts;
mod xfl_shape_tween;
mod xfl_skew_tween;
mod xfl_sound_pkg;
mod xfl_sound_stream_loop;
mod xfl_sound_stream_pkg;
mod xfl_span;
mod xfl_static_justify;
mod xfl_static_text;
mod xfl_style_morph;
mod xfl_text;
mod xfl_text_multi;
mod xfl_text_named;
mod xfl_text_ranges;
mod xfl_timeline;
mod xfl_timeline_pkg;
mod xfl_tween;

mod svg_text_font;
