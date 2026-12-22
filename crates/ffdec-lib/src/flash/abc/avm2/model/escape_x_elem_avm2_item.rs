// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.EscapeXElemAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! Java `equals` casts the other operand to
//! `GraphTargetItem` and compares only the wrapped
//! value, so the two escape items can equal each
//! other — ported as written.)

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use super::escape_x_attr_avm2_item::EscapeXAttrAvm2Item;

/// EscapeXElemAVM2Item item (Java `EscapeXElemAVM2Item`).
#[derive(Debug)]
pub struct EscapeXElemAvm2Item {
    avm2: Avm2ItemBase,
}

impl EscapeXElemAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
        }
    }
}

impl EscapeXElemAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
        }
    }
}

impl EscapeXElemAvm2Item {
    /// Constructs the item (Java constructor; the
    /// expression becomes the base `value`).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        expression: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new_with_value(
                instruction,
                line_start_ins,
                NOPRECEDENCE,
                Some(expression),
            ),
        }
    }

    /// The wrapped expression (Java base `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.avm2.base.value
    }

    /// Java `hashCode()` (constant 3).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        3
    }
}

impl GraphTargetItem for EscapeXElemAvm2Item {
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

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let value_toks: String = self.get_value().map_or_default(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |value| {
                value.tokens(local_data).render_as3()
            })
            .unwrap_or_default()
        });
        ItemTokens::literal_as3(&format!("{{{value_toks}}}"))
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

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        // Java: `(GraphTargetItem) obj` cast, then value
        // comparison — cross-class equality included.
        let other_value = other
            .as_any()
            .downcast_ref::<EscapeXElemAvm2Item>()
            .and_then(EscapeXElemAvm2Item::get_value)
            .or_else(|| {
                other
                    .as_any()
                    .downcast_ref::<EscapeXAttrAvm2Item>()
                    .and_then(EscapeXAttrAvm2Item::get_value)
            });
        match (self.get_value(), other_value) {
            (None, None) => true,
            (Some(a), Some(b)) => crate::graph::graph_target_item::objects_value_equals(a, b),
            _ => false,
        }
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

impl Avm2Item for EscapeXElemAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for EscapeXElemAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
