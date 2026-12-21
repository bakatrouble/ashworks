// SPDX-License-Identifier: LGPL-3.0-or-later
//! Parallel method-body pre-render hook for script export.
//!
//! The token-printer pre-render this used to perform was
//! retired with the genco item layer: method bodies now
//! lower to the asc AST at print time, so there is no
//! rendered text to seed. Bodies convert and lower serially
//! in the pre-pass/print pass.

use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::types::convert_data::ConvertData;
use crate::graph::dotted_chain::DottedChain;

/// No-op (see module docs): kept so batch call sites retain
/// their prefetch seam.
pub(crate) fn prefetch_method_bodies(
    _abc: &Rc<Abc>,
    _convert_data: &mut ConvertData,
    _script_index: i32,
    _class_index: i32,
    _swf_version: i32,
    _fully_qualified_names: &[DottedChain],
    _traits: &[(Trait, bool)],
) {
}
