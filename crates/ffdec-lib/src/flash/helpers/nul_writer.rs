// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.helpers.NulWriter`.
//!
//! Java: `GraphTextWriter` subclass that discards text (counting
//! length) while tracking the loop stack, used for a measuring
//! pass that decides whether loop labels are needed. Rust models
//! the subclass as a mode (`nul_writer`) on the concrete
//! [`GraphTextWriter`]: items take `&mut GraphTextWriter` and ask
//! `is_nul_writer()` where Java uses `instanceof NulWriter`.
//! Loop-stack state and operations live on `GraphTextWriter`
//! (`start_loop`/`end_loop`/`get_loop`/`get_non_switch_loop`/
//! `set_loop_used`/`mark`/`get_mark`) ported from this file.

use crate::flash::helpers::graph_text_writer::GraphTextWriter;

/// Nul writer (Java `NulWriter`): a discarding `GraphTextWriter`.
pub type NulWriter = GraphTextWriter;

/// Constructs a nul writer (Java `new NulWriter()`).
#[must_use]
pub fn new_nul_writer() -> GraphTextWriter {
    GraphTextWriter::nul_writer()
}
