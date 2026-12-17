// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.abc` — decompiler-side
//! ABC pipeline types only (wire ABC decoding itself lives in
//! the in-tree `abc` crate and is reused, not duplicated).

pub mod abc_method_indexing;
pub mod avm2;
pub mod avm2_local_data;
pub mod types;

pub use abc_method_indexing::AbcMethodIndexing;
