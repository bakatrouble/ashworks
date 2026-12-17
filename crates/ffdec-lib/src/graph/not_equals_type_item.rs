// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.NotEqualsTypeItem` (marker
//! interface extending `model.BinaryOp`).

use crate::graph::model::binary_op::BinaryOp;

/// Not-equals type item (Java `NotEqualsTypeItem`).
pub trait NotEqualsTypeItem: BinaryOp {}
