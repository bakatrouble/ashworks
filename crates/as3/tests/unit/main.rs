//! Unit tests for `flex-as3` (moved out of `src/` per the layout rules).
//!
//! Each topic file covers one source module through the public API only.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod bindable;
mod codegen;
mod databinding;
mod dependencies;
mod embed;
mod embed_class_level;
mod fixtures;
mod helpers;
mod host_skin;
mod lowering;
mod managed;
mod metadata;
mod method_calls;
mod parse_depth;
mod pipeline;
mod probe_as3type;
mod probe_genext;
mod probe_longtail;
mod probe_sweep;
mod rewrite;
mod signature;
mod signature_asc;
mod style;
