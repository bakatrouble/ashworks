// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (base) of
//! `com.jpexs.decompiler.flash.action.model.clauses.LoopActionItem`:
//! abstract loop clause base (Java abstract class becomes
//! an embeddable base struct, as with the other port
//! bases).

use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{NOPRECEDENCE, TargetBase};
use crate::graph::loop_::LoopRef;

use super::super::action_item::ActionItemBase;

/// Shared loop-clause state (Java `LoopActionItem`
/// superclass fields).
#[derive(Debug, Clone)]
pub struct LoopActionItemBase {
    /// Item base state.
    pub action_item: ActionItemBase,
    /// Graph loop (Java `loop`).
    pub loop_ref: LoopRef,
}

impl LoopActionItemBase {
    /// Constructs the base (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        loop_ref: LoopRef,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(instruction, line_start_ins, NOPRECEDENCE),
            loop_ref,
        }
    }

    /// Target base (Java superclass fields).
    #[must_use]
    pub fn target_base(&self) -> &TargetBase {
        &self.action_item.base
    }

    /// Mutable target base.
    #[must_use]
    pub fn target_base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }
}
