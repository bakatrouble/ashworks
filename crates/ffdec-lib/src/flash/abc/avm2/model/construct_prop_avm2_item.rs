// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.ConstructPropAVM2Item`
//! (no `toSource` in Java; `spaceBeforeCallParenthesis`
//! / `allowWrapHere` dropped with the plain-core writer).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{
    Avm2Item, Avm2ItemBase, format_property_tokens, get_definition_by_name_tokens,
    objects_hash_code,
};
use super::full_multiname_avm2_item::FullMultinameAvm2Item;

/// Construct-property item (Java `ConstructPropAVM2Item`).
#[derive(Debug)]
pub struct ConstructPropAvm2Item {
    avm2: Avm2ItemBase,
    /// Object (Java `object`).
    pub object: crate::graph::item_arena::ItemId,
    /// Property name (Java `propertyName`).
    pub property_name: crate::graph::item_arena::ItemId,
    /// Arguments (Java `args`).
    pub args: Vec<crate::graph::item_arena::ItemId>,
    /// Declared type (Java `type`).
    pub type_item: Option<crate::graph::item_arena::ItemId>,
    /// Static flag (Java `isStatic`).
    pub is_static: bool,
}

impl ConstructPropAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: arena.copy_subtree(self.object),
            property_name: arena.copy_subtree(self.property_name),
            args: self.args.iter().map(|id| arena.copy_subtree(*id)).collect(),
            type_item: self.type_item.map(|id| arena.copy_subtree(id)),
            is_static: self.is_static,
        }
    }
}

impl ConstructPropAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object,
            property_name: self.property_name,
            args: self.args.clone(),
            type_item: self.type_item,
            is_static: self.is_static,
        }
    }
}

impl ConstructPropAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: crate::graph::item_arena::ItemId,
        property_name: crate::graph::item_arena::ItemId,
        args: Vec<crate::graph::item_arena::ItemId>,
        type_item: Option<crate::graph::item_arena::ItemId>,
        is_static: bool,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            object,
            property_name,
            args,
            type_item,
            is_static,
        }
    }

    /// Java `hashCode()` (`67`-based over object,
    /// property name, args list hash; child hashes via
    /// `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 7;
        hash =
            67 * hash + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.object)));
        hash = 67 * hash
            + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(
                self.property_name,
            )));
        let args_hash: i32 = self.args.iter().fold(1, |acc, arg| {
            31 * acc + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(*arg)))
        });
        hash = 67 * hash + args_hash;
        hash
    }
}

impl GraphTargetItem for ConstructPropAvm2Item {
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
        visitor.visit(self.property_name);
        for arg in &self.args {
            visitor.visit(*arg);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let definition = crate::graph::unit_arena::must_rc(self.property_name)
            .as_any()
            .downcast_ref::<FullMultinameAvm2Item>()
            .and_then(|fm| get_definition_by_name_tokens(fm, local_data));
        let head: String = if let Some(definition) = definition {
            definition.render_as3()
        } else {
            format_property_tokens(
                self.object,
                self.property_name,
                local_data,
                self.is_static,
                false,
            )
            .render_as3()
        };
        let args_toks: Vec<String> = self
            .args
            .iter()
            .map(|arg| {
                crate::graph::item_arena::with_item(*arg, |item| {
                    item.tokens(local_data).render_as3()
                })
                .unwrap_or_default()
            })
            .collect();
        ItemTokens::literal_as3(&format!("new {head}({})", args_toks.join(",")))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        match &self.type_item {
            Some(type_item) => *type_item,
            None => crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed()),
        }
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
            .downcast_ref::<ConstructPropAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object, other_item.object)
                    && objects_value_equals(self.property_name, other_item.property_name)
                    && self.args.len() == other_item.args.len()
                    && self
                        .args
                        .iter()
                        .zip(other_item.args.iter())
                        .all(|(arg, other_arg)| objects_value_equals(*arg, *other_arg))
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

impl Avm2Item for ConstructPropAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for ConstructPropAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
