// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.FalseItem`.

use std::any::Any;

use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::item_tokens::shared_is_as3;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::logical_op_item::LogicalOpItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// FalseItem value (Java `FalseItem`).
#[derive(Debug)]
pub struct FalseItem {
    base: TargetBase,
}

impl FalseItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
        }
    }
}

impl FalseItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
        }
    }
}

impl FalseItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<SourceId>,
        line_start_ins: Option<SourceId>,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, PRECEDENCE_PRIMARY, None),
        }
    }
}

impl SimpleValue for FalseItem {
    fn is_simple_value(&self) -> bool {
        true
    }
}

impl LogicalOpItem for FalseItem {
    fn invert(&self, _src: Option<SourceId>, _self_id: ItemId) -> ItemId {
        // Java: new TrueItem(dialect, getSrc(), getLineStartItem())
        // — the invert() argument is unused.
        alloc_current(Box::new(TrueItem::new(
            self.base.dialect.clone(),
            self.base.src,
            self.base.line_start_item,
        )))
    }
}

impl FalseItem {
    #[expect(
        clippy::unused_self,
        reason = "constant token tree; shared dispatch shape"
    )]
    fn tokens_text(&self, local_data: &LocalData) -> String {
        let _ = local_data;
        "false".to_string()
    }
}

impl GraphTargetItem for FalseItem {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
    fn get_through_not_compilable<'a>(&self, self_id: ItemId) -> Option<ItemId> {
        Some(self_id)
    }
    fn base(&self) -> &TargetBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }
    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        ItemTokens::shared(
            self.tokens_text(local_data),
            shared_is_as3(self.base().dialect.as_deref(), local_data),
        )
    }

    fn is_compile_time(&self) -> bool {
        true
    }
    fn get_result(&self) -> Option<EcmaValue> {
        Some(EcmaValue::Bool(false))
    }
    fn has_return_value(&self) -> bool {
        true
    }
    fn return_type(&self, _self_id: ItemId) -> ItemId {
        alloc_current(Box::new(TypeItem::boolean()))
    }
    fn invert(&self, src: Option<SourceId>, self_id: ItemId) -> ItemId {
        // Java: the LogicalOpItem invert override also serves as
        // GraphTargetItem.invert for this class.
        <Self as LogicalOpItem>::invert(self, src, self_id)
    }
    fn item_equals(&self, other: &ItemRc) -> bool {
        // Java equals: any instance of the same class.
        other.as_any().downcast_ref::<FalseItem>().is_some()
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl PartialEq for FalseItem {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for FalseItem {}

impl Hash for FalseItem {
    fn hash<H: Hasher>(&self, _state: &mut H) {
        // Java hashCode() = 3 for all instances.
    }
}

/// Java `hashCode()` = 3.
#[must_use]
pub fn java_hash_code() -> i32 {
    3
}
