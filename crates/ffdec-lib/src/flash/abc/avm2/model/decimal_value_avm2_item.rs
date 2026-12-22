//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.DecimalValueAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`; Java
//! `getResult` returns the `Decimal128` object — landed
//!  with the decoder subset.)

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use super::number_value_avm2_item::NumberValueAvm2Item;

/// Decimal value item (Java `DecimalValueAVM2Item`).
#[derive(Debug)]
pub struct DecimalValueAvm2Item {
    avm2: Avm2ItemBase,
    /// Value (Java `value` `Decimal128`).
    pub value: crate::flash::abc::types::decimal128::Decimal128,
}

impl DecimalValueAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            value: self.value.clone(),
        }
    }
}

impl DecimalValueAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            value: self.value.clone(),
        }
    }
}

impl DecimalValueAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        value: crate::flash::abc::types::decimal128::Decimal128,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(
                instruction,
                line_start_ins,
                crate::graph::graph_target_item::PRECEDENCE_PRIMARY,
            ),
            value,
        }
    }

    /// Java `hashCode()` (`53`-based over the value's
    /// hash; rendered-text stand-in).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        53 * 7 + super::string_avm2_item::java_string_hash(&self.value.to_action_script_string())
    }
}

impl GraphTargetItem for DecimalValueAvm2Item {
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

    fn tokens(&self, _local_data: &LocalData) -> ItemTokens {
        // Java: value.toActionScriptString().
        ItemTokens::literal_as3(&self.value.to_action_script_string())
    }

    fn get_result(&self) -> Option<crate::flash::EcmaValue> {
        // Java DecimalValueAVM2Item.getResult returns the
        // Decimal128 object.
        Some(crate::flash::EcmaValue::Decimal(self.value.clone()))
    }

    fn is_compile_time(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::number()))
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<DecimalValueAvm2Item>()
            .is_some_and(|other_item| other_item.value == self.value)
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

impl Avm2Item for DecimalValueAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl NumberValueAvm2Item for DecimalValueAvm2Item {}

impl SimpleValue for DecimalValueAvm2Item {
    fn is_simple_value(&self) -> bool {
        true
    }
}
