// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.operations.DeletePropertyAVM2Item`
//! (`toSource` via parser/script property items deferred
//! with that slice; the property-only constructor's
//! missing property name prints the object alone where
//! Java would NPE in `formatProperty`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_UNARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::avm2_item::{Avm2ItemBase, format_property_tokens, objects_hash_code};

/// Delete-property item (Java `DeletePropertyAVM2Item`).
#[derive(Debug)]
pub struct DeletePropertyAvm2Item {
    avm2: Avm2ItemBase,
    /// Object (Java `object`).
    pub object: crate::graph::item_arena::ItemId,
    /// Property name (Java `propertyName`).
    pub property_name: Option<crate::graph::item_arena::ItemId>,
    /// Source line (Java `line`, property constructor).
    line: i32,
    /// Static flag (Java `isStatic`).
    pub is_static: bool,
}

impl DeletePropertyAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: arena.copy_subtree(self.object),
            property_name: self.property_name.map(|id| arena.copy_subtree(id)),
            line: self.line,
            is_static: self.is_static,
        }
    }
}

impl DeletePropertyAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object,
            property_name: self.property_name,
            line: self.line,
            is_static: self.is_static,
        }
    }
}

impl DeletePropertyAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: crate::graph::item_arena::ItemId,
        property_name: Option<crate::graph::item_arena::ItemId>,
        is_static: bool,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_UNARY),
            object,
            property_name,
            line: 0,
            is_static,
        }
    }

    /// Constructs from a property item alone (Java
    /// property constructor).
    #[must_use]
    pub fn new_for_property(property: crate::graph::item_arena::ItemId, line: i32) -> Self {
        Self {
            avm2: Avm2ItemBase::new(None, None, PRECEDENCE_UNARY),
            object: property,
            property_name: None,
            line,
            is_static: false,
        }
    }

    /// Source line (Java `line`).
    #[must_use]
    pub fn line(&self) -> i32 {
        self.line
    }

    /// Java `hashCode()` (`53`-based over object and
    /// property name; child hashes via
    /// `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 3;
        hash =
            53 * hash + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.object)));
        hash = 53 * hash
            + objects_hash_code(
                self.property_name
                    .and_then(crate::graph::item_arena::item_rc)
                    .as_ref()
                    .map(|rc| &***rc),
            );
        hash
    }
}

impl GraphTargetItem for DeletePropertyAvm2Item {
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
        visitor.visit(self.object);
        if let Some(property_name) = self.property_name {
            visitor.visit(property_name);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let inner: String = if let Some(property_name) = &self.property_name {
            format_property_tokens(
                self.object,
                *property_name,
                local_data,
                self.is_static,
                false,
            )
            .render_as3()
        } else {
            crate::graph::item_arena::with_item(self.object, |item| {
                item.tokens(local_data).render_as3()
            })
            .unwrap_or_default()
        };
        ItemTokens::literal_as3(&format!("delete {inner}"))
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

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<DeletePropertyAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object, other_item.object)
                    && match (&self.property_name, &other_item.property_name) {
                        (None, None) => true,
                        (Some(a), Some(b)) => objects_value_equals(*a, *b),
                        _ => false,
                    }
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

impl crate::flash::abc::avm2::model::avm2_item::Avm2Item for DeletePropertyAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for DeletePropertyAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
