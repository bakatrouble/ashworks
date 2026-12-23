// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.CompoundableBinaryOpAs12`:
//! marker sub-interface of `CompoundableBinaryOp` for the
//! AS1/2 binary operations (compound assignment targets
//! such as `+=`).

use crate::graph::model::compoundable_binary_op::CompoundableBinaryOp;

/// Compoundable AS1/2 binary operation (Java
/// `CompoundableBinaryOpAs12`).
pub trait CompoundableBinaryOpAs12: CompoundableBinaryOp {}
