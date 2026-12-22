// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.DoubleValueAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::any::Any;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::ecma::number_to_string;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use super::number_value_avm2_item::NumberValueAvm2Item;
use crate::flash::abc::avm2::instructions::Avm2Instruction;

/// Double value item (Java `DoubleValueAVM2Item`).
#[derive(Debug)]
pub struct DoubleValueAvm2Item {
    avm2: Avm2ItemBase,
    /// Double value (Java `value`).
    pub value: f64,
}

impl DoubleValueAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            value: self.value,
        }
    }
}

impl DoubleValueAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            value: self.value,
        }
    }
}

impl DoubleValueAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        value: f64,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            value,
        }
    }

    /// Java `hashCode()` (53-based over `Double.hashCode`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        53 * 7 + java_double_hash(self.value)
    }
}

/// Java `Double.hashCode` (64-bit bits folded).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "Java Double.hashCode folds the 64 bits to the low 32 bits"
)]
pub fn java_double_hash(value: f64) -> i32 {
    let bits = value.to_bits();
    (bits ^ (bits >> 32)) as i32
}

impl GraphTargetItem for DoubleValueAvm2Item {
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
        ItemTokens::literal_as3(&number_to_string(self.value))
    }

    fn is_compile_time(&self) -> bool {
        true
    }

    fn get_result(&self) -> Option<EcmaValue> {
        Some(EcmaValue::Number(self.value))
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

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    #[expect(
        clippy::float_cmp,
        reason = "Java Double.equals compares by bit value, mirrored here"
    )]
    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<DoubleValueAvm2Item>()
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

impl Avm2Item for DoubleValueAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl NumberValueAvm2Item for DoubleValueAvm2Item {}

impl SimpleValue for DoubleValueAvm2Item {
    fn is_simple_value(&self) -> bool {
        true
    }
}

impl PartialEq for DoubleValueAvm2Item {
    fn eq(&self, other: &Self) -> bool {
        other.value == self.value
    }
}

impl Hash for DoubleValueAvm2Item {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.java_hash_code().hash(state);
    }
}
