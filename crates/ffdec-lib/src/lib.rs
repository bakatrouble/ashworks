// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ffdec-lib`: faithful file-by-file Rust port of JPEXS FFDec
//! `ffdec_lib`'s decompiler part (`com.jpexs.decompiler.graph` plus the
//! `com.jpexs.decompiler.flash` ABC->source pipeline classes it
//! consumes).
//!
//! Porting rules:
//! - one Java file maps to one Rust module with the same semantics;
//!   Java inheritance becomes a Rust trait plus a shared base struct
//!   (`TargetBase`), Java object identity for `GraphPart` becomes
//!   `Rc<RefCell<GraphPart>>` (`GraphPartRef`) with Java's
//!   `(start, end)` equality;
//! - deviations forced by Rust (ownership, no exceptions, no SWF/ABC
//!   types until their own port slice lands) are documented in the
//!   module doc comment of the affected file.
//!
//! This crate is LGPL-3.0-or-later and is for inspection/decompilation
//! tooling only; it is never linked into compiler crates.

/// Leaf container modules (defined in `ffdec-swf`,
/// the SWF container crate); re-exported here for
/// the existing crate-root paths.
pub use ffdec_swf::{
    app_resources, dotted_chain, end_of_stream_exception, helpers, identifiers, numconv, swf,
    swf_input_stream,
};
pub mod flash;
/// Graph engine (defined in `ffdec-graph`); re-exported
/// here for the existing `graph::` path.
pub use ffdec_graph as graph;

/// IR lowering/printing passes (`ffdec-graph`'s `ir`
/// submodule, internal to the graph crate); re-exported
/// here for the existing `ir::` path.
pub use ffdec_graph::ir;
