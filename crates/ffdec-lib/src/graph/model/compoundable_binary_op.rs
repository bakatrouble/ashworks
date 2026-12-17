// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.CompoundableBinaryOp`:
//! marker interface extending `BinaryOp` (compound assignment
//! targets such as `+=`).

use super::binary_op::BinaryOp;

/// Compoundable binary operation (Java `CompoundableBinaryOp`).
pub trait CompoundableBinaryOp: BinaryOp {}
