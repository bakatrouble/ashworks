//! Unit tests for `golden-harness` (public API only; see `src/` for the code).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod abc_canon;
mod assets_swf_hash;
mod font3_cmp;
mod parity_mask;
mod reference_sdk;
mod reference_swfstable;
mod shape_cmp;
mod stage_snapshot;
mod staging;
mod swc_digest;
mod swf_parity;
mod swf_parity_masks;
