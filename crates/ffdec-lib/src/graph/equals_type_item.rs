// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.EqualsTypeItem` (marker
//! interface extending `model.BinaryOp`).

use crate::graph::model::binary_op::BinaryOp;

/// Equals type item (Java `EqualsTypeItem`).
pub trait EqualsTypeItem: BinaryOp {}
