// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.FalseItem`.

use std::any::Any;

use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::logical_op_item::LogicalOpItem;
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
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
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
        src: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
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
    fn invert(
        &self,
        _src: Option<crate::graph::item_arena::SourceId>,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        // Java: new TrueItem(dialect, getSrc(), getLineStartItem())
        // — the invert() argument is unused.
        crate::graph::item_arena::alloc_current(Box::new(
            crate::graph::model::true_item::TrueItem::new(
                self.base.dialect.clone(),
                self.base.src,
                self.base.line_start_item,
            ),
        ))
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
        Some(EcmaValue::Bool(false))
    }
    fn has_return_value(&self) -> bool {
        true
    }
    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::boolean()))
    }
    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }
    fn invert(
        &self,
        src: Option<crate::graph::item_arena::SourceId>,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        // Java: the LogicalOpItem invert override also serves as
        // GraphTargetItem.invert for this class.
        <Self as LogicalOpItem>::invert(self, src, self_id)
    }
    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        // Java equals: any instance of the same class.
        other.as_any().downcast_ref::<FalseItem>().is_some()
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
