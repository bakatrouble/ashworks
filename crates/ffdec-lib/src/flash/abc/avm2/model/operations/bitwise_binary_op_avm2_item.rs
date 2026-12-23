// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (base) of
//! `com.jpexs.decompiler.flash.abc.avm2.model.operations.BitwiseBinaryOpAVM2Item`:
//! abstract intermediate (constructor only in Java);
//! concrete bitwise items embed this base, which embeds
//! the shared `BinaryOpItemBase` with the AVM2 dialect.

use std::rc::Rc;

use ash_ast::as2::ast::BinaryOperator;

use crate::graph::model::binary_op_item::BinaryOpItemBaseInputs;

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

/// Arguments for [`new`].
pub struct BitwiseBinaryOpAvm2ItemBaseInputs {
    pub instruction: Option<Rc<Avm2Instruction>>,
    pub line_start_ins: Option<Rc<Avm2Instruction>>,
    pub precedence: i32,
    pub left_side: ItemId,
    pub right_side: ItemId,
    pub operator: BinaryOperator,
    pub coerce_left: Option<String>,
    pub coerce_right: Option<String>,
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
    #[must_use]
    pub fn new(args: BitwiseBinaryOpAvm2ItemBaseInputs) -> Self {
        let BitwiseBinaryOpAvm2ItemBaseInputs {
            instruction,
            line_start_ins,
            precedence,
            left_side,
            right_side,
            operator,
            coerce_left,
            coerce_right,
        } = args;
        Self {
            bin: BinaryOpItemBase::new(
                coerce_right,
                &BinaryOpItemBaseInputs {
                    dialect: Some(Avm2GraphTargetDialect::instance()),
                    instruction: instruction.map(|ins| alloc_source_current(ins)),
                    line_start_item: line_start_ins.map(|ins| alloc_source_current(ins)),
                    precedence,
                    left_side,
                    right_side,
                    operator,
                    coerce_left,
                },
            ),
        }
    }
}
