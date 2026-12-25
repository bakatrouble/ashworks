//! `flex-xfl-compile`: the XFL -> SWF compiler (moved out of
//! `flex-media`): document/timeline lowering, shape, text,
//! tween, filter, sound and registration lowering over the
//! `flex-xfl` model. Transcoders (fonts, images, audio, SVG/FXG)
//! live in `flex-media` and are consumed here (`ash_media::font`,
//! `ash_media::image`, `ash_media::mp3`, `ash_media::zlib`).
//!
//! `xfl_font_ranges.generated.rs` (18.8k generated lines) moved with
//! this crate: its only consumer is `xfl_font_embed` (XFL font
//! embedding), so it belongs to the XFL compiler, not the
//! transcoder crate.

pub mod xfl;
pub(crate) mod xfl_bitmap;
pub(crate) mod xfl_bitmap_char;
pub(crate) mod xfl_bitmap_choice;
pub(crate) mod xfl_blend;
pub mod xfl_button;
pub(crate) mod xfl_decompose;
pub(crate) mod xfl_document;
pub(crate) mod xfl_filters;
pub(crate) mod xfl_frame;
pub(crate) mod xfl_gradient;
pub(crate) mod xfl_hints;
pub(crate) mod xfl_leaves;
pub(crate) mod xfl_leftover;
pub(crate) mod xfl_mask;
pub(crate) mod xfl_measure;
pub(crate) mod xfl_merge;
pub(crate) mod xfl_morph;
pub(crate) mod xfl_morph_emit;
pub(crate) mod xfl_morph_shape;
pub(crate) mod xfl_paint;
pub mod xfl_place;
pub(crate) mod xfl_publish;
pub(crate) mod xfl_scale_grid;
pub use xfl_publish::{
    PublishHeaderOptions, publish_as3_optimize, publish_as3_strict, publish_header_options,
    publish_omit_trace, publish_settings_problem,
};
pub(crate) mod xfl_filter_curves;
pub(crate) mod xfl_filter_support;
pub(crate) mod xfl_font_embed;
#[path = "xfl_font_ranges.generated.rs"]
pub(crate) mod xfl_font_ranges;
pub(crate) mod xfl_graphic;
pub(crate) mod xfl_motion_object;
pub mod xfl_registration;
pub(crate) mod xfl_scripts;
pub(crate) mod xfl_sound;
pub mod xfl_sprite;
mod xfl_sprite_alloc;

mod xfl_static_font;
pub(crate) mod xfl_static_fresh;
pub(crate) mod xfl_static_layout;
pub(crate) mod xfl_static_runs;
pub(crate) mod xfl_static_text;

pub(crate) mod xfl_stream;
pub(crate) mod xfl_stream_loop;
pub(crate) mod xfl_stream_mp3;
pub(crate) mod xfl_symbol_sprite;
pub mod xfl_text;
pub(crate) mod xfl_text_html;
pub(crate) mod xfl_timemap;
pub(crate) mod xfl_tween;

pub use xfl::{lower_shape, shape_payload};
pub use xfl_bitmap::{
    lower_document, lower_document_with_generator, lower_document_with_package,
    lower_document_with_package_and_generator,
};
pub use xfl_morph_shape::{MorphFallback, MorphFallbackReason};
pub use xfl_registration::{
    DocumentRegistration, LinkedRegistration, RegistrationGate, RegistrationRecord,
    RegistrationReport, SymbolRegistration, defined_sprite_ids, linkage_records,
    lower_document_with_package_and_generator_report, media_linkage_class, registration_records,
    registration_report, remap_registration_records, symbol_linkage_class,
};
pub use xfl_scripts::{
    FrameScript, TimelineClasses, TimelineGenerator, TimelineIdentity, TimelineRequest,
    TimelineSlot, document_frame_scripts,
};
pub use xfl_sprite::{FileResolver, Lowerer};
