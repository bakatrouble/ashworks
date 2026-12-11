// SPDX-License-Identifier: LGPL-3.0-or-later
//! Thin adapter over the Apache `swf-inspect` symbolic ABC renderer.
//!
//! The order-independent symbolic dump (every pool index resolved,
//! methods keyed by owner/content, branches as instruction labels)
//! is owned by `swf_inspect::abc_symbolic`; this module only forwards
//! the structured `AbcFile` our transplant code and tests compare.
use swf::avm2::types::AbcFile;

/// Render `abc` as order-independent symbolic text (see
/// `swf_inspect::render_symbolic_abc`).
#[must_use]
pub fn dump_abc(abc: &AbcFile) -> String {
    swf_inspect::render_symbolic_abc(abc)
}
