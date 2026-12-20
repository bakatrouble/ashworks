//! Framework linkage: real `library.swf` ABCs from the SWC libpath.
//!
//! Java map:
//!
//! - `CompilerSwcContext` / `SwcLibrary` + `SwcScript.getABC()` →
//!   [`flex_swc::SwcContext::abc_for_def`]: merged def→script lookup joined to
//!   the script's `DoABC2` bytes via [`flex_swc::LibrarySwfIndex`] (last wins,
//!   like `SwcScript.setABC`).
//! - `CULinkable` (`unit.inheritance` → prerequisites; `unit.expressions` +
//!   `unit.namespaces` + `unit.types` + `extraClasses` + `resourceBundles` →
//!   dependencies) → here the catalog `<dep type>` split: `i` is a
//!   prerequisite, `n`/`s`/`e` (and untyped) are plain dependencies.
//! - `DependencyWalker.traverse` (`LinkState` + DFS over prerequisites, queue
//!   over dependencies, `allowExternal` on the last frame, `exportIncludes`)
//!   → [`resolve_framework_closure`]: only the definitions actually reachable
//!   from the compiled units' references are visited, depth-first with
//!   prerequisites before their dependants — the same observable order as
//!   Java's `SimpleMovie`/`FlexMovie` frame export.
//! - Linkage roles (`CompilerSwcContext.load`): `Library` links, `External`
//!   and `Rsl` are type-check-only (referenced, never linked), `Include`
//!   force-links even when unreferenced.
//!
//! Gaps (noted, not hidden): no multi-frame split (blocker 3 — every
//! reachable script lands on the single frame, prereq-ordered); no PostLink
//! ABC merge into `frameN` blobs (the DoABC names stay catalog script names,
//! which is the pre-merge fidelity); no `DefineTag.getReferences()` walk
//! (the ABC bytes already bundle what the script needs).

mod loader_claim;
mod traverse;
mod types;

pub use loader_claim::{
    loader_closure_scripts, loader_frame_claims, referenced_qnames, unit_defines,
};
pub use traverse::resolve_framework_closure;
pub use types::{
    FrameworkClosure, FrameworkError, FrameworkScript, VERSION_STAMP_DEF, VERSION_STAMP_SOURCE,
    is_version_stamp, movie_keep_metadata,
};
