// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (base) of
//! `com.jpexs.decompiler.flash.abc.avm2.model.operations.BitwiseBinaryOpAVM2Item`:
//! abstract intermediate (constructor only in Java);
//! concrete bitwise items embed this base, which embeds
//! the shared `BinaryOpItemBase` with the AVM2 dialect.

use std::rc::Rc;

use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::model::binary_op_item::BinaryOpItemBase;

/// Shared bitwise-binary-operation state (Java
/// `BitwiseBinaryOpAVM2Item` fields via `BinaryOpItem`).
#[derive(Debug, Clone)]
pub struct BitwiseBinaryOpAvm2ItemBase {
    /// Shared binary-operation state.
    pub bin: BinaryOpItemBase,
}

impl BitwiseBinaryOpAvm2ItemBase {
    /// Constructs the shared state (Java constructor).
    #[expect(clippy::too_many_arguments, reason = "Java constructor arity")]
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        precedence: i32,
        left_side: crate::graph::item_arena::ItemId,
        right_side: crate::graph::item_arena::ItemId,
        operator: impl Into<String>,
        coerce_left: Option<String>,
        coerce_right: Option<String>,
    ) -> Self {
        Self {
            bin: BinaryOpItemBase::new(
                Some(Avm2GraphTargetDialect::instance()),
                instruction.map(|ins| ins as Rc<dyn GraphSourceItem>),
                line_start_ins.map(|ins| ins as Rc<dyn GraphSourceItem>),
                precedence,
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                    left_side,
                )),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                    right_side,
                )),
                operator,
                coerce_left,
                coerce_right,
            ),
        }
    }
}
