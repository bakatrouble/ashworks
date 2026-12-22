// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (base) of
//! `com.jpexs.decompiler.flash.abc.avm2.model.operations.BitwiseBinaryOpAVM2Item`:
//! abstract intermediate (constructor only in Java);
//! concrete bitwise items embed this base, which embeds
//! the shared `BinaryOpItemBase` with the AVM2 dialect.

use std::rc::Rc;

use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::unit_arena::alloc_source_current;

/// Shared bitwise-binary-operation state (Java
/// `BitwiseBinaryOpAVM2Item` fields via `BinaryOpItem`).
#[derive(Debug)]
pub struct BitwiseBinaryOpAvm2ItemBase {
    /// Shared binary-operation state.
    pub bin: BinaryOpItemBase,
}

impl BitwiseBinaryOpAvm2ItemBase {
    /// Field-wise copy (explicit arena copy primitive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            bin: self.bin.arena_copy(),
        }
    }

    /// Field-wise mapped copy (sub-item ids remapped via
    /// `ItemArena::copy_subtree`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            bin: self.bin.arena_copy_mapped(arena),
        }
    }

    /// Constructs the shared state (Java constructor).
    #[expect(
        clippy::too_many_arguments,
        reason = "initializes every independent field at each call site; no shared subset to bundle"
    )]
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        precedence: i32,
        left_side: ItemId,
        right_side: ItemId,
        operator: impl Into<String>,
        coerce_left: Option<String>,
        coerce_right: Option<String>,
    ) -> Self {
        Self {
            bin: BinaryOpItemBase::new(
                Some(Avm2GraphTargetDialect::instance()),
                instruction.map(|ins| alloc_source_current(ins)),
                line_start_ins.map(|ins| alloc_source_current(ins)),
                precedence,
                left_side,
                right_side,
                operator,
                coerce_left,
                coerce_right,
            ),
        }
    }
}
