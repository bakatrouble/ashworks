//! Driver contracts: slots, stages, and the sub-compiler / pre-link / benchmark seams.
//!
//! The contract types themselves live in `flex_resolve::api`
//! (FLEX-289: adapters in the front-end crates implement them
//! without depending on this crate); this module re-exports
//! them plus the rayon batch helpers' driver-crate aliases.

pub use flex_resolve::api::{
    CompilerSlot, NoPreLink, Parse1Prepared, PreCompileExtension, PreCompileInputs, PreLink, Stage,
    SubCompiler,
};
pub use flex_resolve::mime;

pub(crate) use flex_resolve::pool::{rayon_batch, rayon_batch_mut, rayon_batch_zip_mut};
