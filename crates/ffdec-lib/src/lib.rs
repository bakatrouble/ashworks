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

pub mod app_resources;
pub mod dotted_chain;
pub mod end_of_stream_exception;
pub mod flash;
pub mod graph;
pub mod helpers;
pub mod identifiers;
pub mod numconv;
pub mod swf;
pub mod swf_input_stream;

/// IR lowering/printing passes (`graph::ir`): graph and IR are
/// mutually dependent, so they form one module tree; re-exported
/// here for the existing `ir::` path.
pub use graph::ir;
