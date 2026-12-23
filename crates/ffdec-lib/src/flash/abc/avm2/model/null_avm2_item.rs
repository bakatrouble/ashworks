// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.NullAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::hash::{Hash, Hasher};
use std::rc::Rc;

use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind};

use crate::flash::EcmaValue;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::{PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::alloc_current;

/// Null value item (Java `NullAVM2Item`).
#[derive(Debug)]
pub struct NullAvm2Item {
    avm2: Avm2ItemBase,
}

impl NullAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
        }
    }
}

impl NullAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
        }
    }
}

impl NullAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
        }
    }
}

impl NullAvm2Item {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    pub(crate) fn tokens(_shared: &SharedContext, _state: &RenderState) -> ItemTokens {
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Null))
    }

    pub(crate) fn is_compile_time() -> bool {
        true
    }

    pub(crate) fn get_result() -> EcmaValue {
        EcmaValue::Null
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        alloc_current(Box::new(TypeItem::from_chain(DottedChain::null())))
    }

    pub(crate) fn item_equals(other: &ItemRc) -> bool {
        other.as_item::<NullAvm2Item>().is_some()
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for NullAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for NullAvm2Item {
    fn is_simple_value(&self) -> bool {
        true
    }
}

impl PartialEq for NullAvm2Item {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for NullAvm2Item {}

impl Hash for NullAvm2Item {
    fn hash<H: Hasher>(&self, _state: &mut H) {
        // Java hashCode() = 3 for all instances.
    }
}

/// Java `hashCode()` = 3.
#[must_use]
pub fn java_hash_code() -> i32 {
    3
}
