// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.NextValueAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! `spaceBeforeCallParenthesis` has no plain-core
//! writer equivalent and is dropped, as in prior items).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{
    GraphTargetItem, NOPRECEDENCE, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};

/// Next-value item (Java `NextValueAVM2Item`).
#[derive(Debug)]
pub struct NextValueAvm2Item {
    avm2: Avm2ItemBase,
    /// Index (Java `index`).
    pub index: crate::graph::item_arena::ItemId,
    /// Object (Java `obj`).
    pub obj: crate::graph::item_arena::ItemId,
    /// Local register holding the result, when assigned
    /// (Java `localReg`).
    pub local_reg: Option<crate::graph::item_arena::ItemId>,
}

impl NextValueAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            index: arena.copy_subtree(self.index),
            obj: arena.copy_subtree(self.obj),
            local_reg: self.local_reg.map(|id| arena.copy_subtree(id)),
        }
    }
}

impl NextValueAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            index: self.index,
            obj: self.obj,
            local_reg: self.local_reg,
        }
    }
}

impl NextValueAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        index: crate::graph::item_arena::ItemId,
        obj: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, NOPRECEDENCE),
            index,
            obj,
            local_reg: None,
        }
    }

    /// Java `hashCode()` (`53`-based over index and obj;
    /// child hashes via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 5;
        hash =
            53 * hash + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.index)));
        hash = 53 * hash + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.obj)));
        hash
    }
}

impl GraphTargetItem for NextValueAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.index);
        visitor.visit(self.obj);
        if let Some(local_reg) = self.local_reg
            && local_reg != self.index
        {
            visitor.visit(local_reg);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        if let Some(local_reg) = &self.local_reg {
            let local_reg_toks =
                crate::graph::item_arena::with_item(*local_reg, |item| item.tokens(local_data))
                    .unwrap_or_default()
                    .render_as3();
            return ItemTokens::literal_as3(&(local_reg_toks));
        }
        ItemTokens::literal_as3(&format!(
            "§§nextvalue({},{})",
            crate::graph::item_arena::with_item(self.index, |item| item.tokens(local_data))
                .unwrap_or_default()
                .render_as3(),
            crate::graph::item_arena::with_item(self.obj, |item| item.tokens(local_data))
                .unwrap_or_default()
                .render_as3()
        ))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<NextValueAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.index, other_item.index)
                    && objects_value_equals(self.obj, other_item.obj)
            })
    }

    fn arena_deep_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for NextValueAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for NextValueAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
