//! Unit tests for `flex-xfl-compile` (public API only; see `src/` for the code;
//! moved from `flex-media` tests).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod xfl;
mod xfl_adjust;
mod xfl_auto_morph;
mod xfl_bevel;
mod xfl_bitmap;
mod xfl_bitmap_fills;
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
mod xfl_device_static_text;
mod xfl_document_timeline;
mod xfl_filter;
mod xfl_gate_reasons;
mod xfl_glow_blur;
mod xfl_grad_filters;
mod xfl_gradient;
mod xfl_gradient_morph;
mod xfl_graphic;
mod xfl_graphic_flatten;
mod xfl_graphic_tween;
mod xfl_hint_group;
mod xfl_hint_morph;
mod xfl_hint_multi;
mod xfl_matrix_morph;
mod xfl_merge;
mod xfl_morph_fallback;
mod xfl_morph_support;
mod xfl_motion_filter;
mod xfl_motion_gradient;
mod xfl_motion_object;
mod xfl_motion_reflect;
mod xfl_multi_scene;
mod xfl_plain_tween;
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
mod xfl_sound_stream_mp3;
mod xfl_sound_stream_pkg;
mod xfl_span;
mod xfl_sprite_swap;
mod xfl_stack_depth;
mod xfl_static_justify;
mod xfl_static_library;
mod xfl_static_text;
mod xfl_style_morph;
mod xfl_text;
mod xfl_text_multi;
mod xfl_text_named;
mod xfl_text_ranges;
mod xfl_text_styles;
mod xfl_timeline;
mod xfl_timeline_pkg;
mod xfl_tween;
