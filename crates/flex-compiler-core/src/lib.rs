//! `flex-compiler-core`: compatibility facade over the split
//! crates (FLEX-289 part 2).
//!
//! The implementation now lives in `flex-driver` (driver,
//! adapters, cache, watch), `flex-resolve` (resolve, unit model,
//! `abc_emit`), and `flex-prelink` (prelink, codegen); new code
//! depends on those crates directly. This facade exists only so
//! `ffdec-lib`'s dev-dependency round-trip tests — which reach
//! `flex_compiler_core::adapters::xfl` and
//! `flex_compiler_core::abc_emit` — keep compiling without
//! touching the `ffdec-lib` crate in the split. Delete this
//! crate (and point that dev-dependency at `flex-driver` /
//! `flex-resolve`) when ffdec-lib is next touched.

pub use flex_driver::adapters;
pub use flex_resolve::abc_emit;
