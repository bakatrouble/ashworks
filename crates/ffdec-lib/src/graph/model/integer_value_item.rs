// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.IntegerValueItem`.

use std::any::Any;

use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::integer_value_type_item::IntegerValueTypeItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Integer value item (Java `IntegerValueItem`).
#[derive(Debug)]
pub struct IntegerValueItem {
    base: TargetBase,
    int_value: i32,
}

impl IntegerValueItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            int_value: self.int_value,
        }
    }
}

impl IntegerValueItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            int_value: self.int_value,
        }
    }
}

impl IntegerValueItem {
    /// Constructs an integer value item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        value: i32,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, PRECEDENCE_PRIMARY, None),
            int_value: value,
        }
    }

    /// Java `hashCode()` (`83`-based over the value).
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        83 * 3 + self.int_value
    }
}

impl IntegerValueTypeItem for IntegerValueItem {
    fn int_value(&self) -> i32 {
        self.int_value
    }
}

impl SimpleValue for IntegerValueItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl IntegerValueItem {
    fn tokens_text(&self, _local_data: &LocalData) -> String {
        self.int_value.to_string()
    }
}

impl GraphTargetItem for IntegerValueItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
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
        &self.base
    }
    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        crate::graph::item_tokens::ItemTokens::shared(
            self.tokens_text(local_data),
            crate::graph::item_tokens::shared_is_as3(self.base().dialect.as_deref(), local_data),
        )
    }

    fn is_compile_time(&self) -> bool {
        true
    }
    fn get_result(&self) -> Option<EcmaValue> {
        // Java: (long) intValue — modeled as Number (ECMAScript).
        Some(EcmaValue::Number(f64::from(self.int_value)))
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
        match other.as_any().downcast_ref::<IntegerValueItem>() {
            Some(other_item) => self.int_value == other_item.int_value,
            None => false,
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

impl PartialEq for IntegerValueItem {
    fn eq(&self, other: &Self) -> bool {
        self.int_value == other.int_value
    }
}

impl Eq for IntegerValueItem {}

impl Hash for IntegerValueItem {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.hash_code().hash(state);
    }
}
