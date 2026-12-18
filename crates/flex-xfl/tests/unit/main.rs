//! Unit tests for the `flex-xfl` crate (one module per topic).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod corpus;
mod morph_hints;
mod publish_settings;
mod stored_morph;
mod text_run;
mod tlf_dynamic;
mod xfl;
mod xfl_blend;
mod xfl_component;
mod xfl_depth;
mod xfl_filter;
mod xfl_interior;
mod xfl_motion_object;
mod xfl_package;
mod xfl_package_name;
mod xfl_parallel;
mod xfl_primitive;
mod xfl_write_roundtrip;
