// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.ConstructAVM2Item`
//! (`toSource` has no Java counterpart here — none
//! ported; `InitVectorAVM2Item` early-out waits for
//! that item; `spaceBeforeCallParenthesis` /
//! `allowWrapHere` dropped with the plain-core writer).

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

use super::avm2_item::{Avm2Item, Avm2ItemBase, get_definition_by_name_tokens, objects_hash_code};
use super::call_avm2_item::CallAvm2Item;
use super::call_method_avm2_item::CallMethodAvm2Item;
use super::call_property_avm2_item::CallPropertyAvm2Item;
use super::call_static_avm2_item::CallStaticAvm2Item;
use super::call_super_avm2_item::CallSuperAvm2Item;
use super::full_multiname_avm2_item::FullMultinameAvm2Item;
use super::get_property_avm2_item::GetPropertyAvm2Item;
use super::new_function_avm2_item::NewFunctionAvm2Item;

/// Construct item (Java `ConstructAVM2Item`).
#[derive(Debug)]
pub struct ConstructAvm2Item {
    avm2: Avm2ItemBase,
    /// Constructor object (Java `object`).
    pub object: crate::graph::item_arena::ItemId,
    /// Arguments (Java `args`).
    pub args: Vec<crate::graph::item_arena::ItemId>,
}

impl ConstructAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: arena.copy_subtree(self.object),
            args: self.args.iter().map(|id| arena.copy_subtree(*id)).collect(),
        }
    }
}

impl ConstructAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object,
            args: self.args.clone(),
        }
    }
}

impl ConstructAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: crate::graph::item_arena::ItemId,
        args: Vec<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            object,
            args,
        }
    }

    /// Java `hashCode()` (`59`-based over object and
    /// args list hash; child hashes via
    /// `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 7;
        hash =
            59 * hash + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.object)));
        let args_hash: i32 = self.args.iter().fold(1, |acc, arg| {
            31 * acc + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(*arg)))
        });
        hash = 59 * hash + args_hash;
        hash
    }
}

impl GraphTargetItem for ConstructAvm2Item {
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
        for arg in &self.args {
            visitor.visit(*arg);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let object_rc = crate::graph::unit_arena::must_rc(self.object);
        let object_any = object_rc.as_any();
        if object_any.downcast_ref::<NewFunctionAvm2Item>().is_some() {
            let object_toks = crate::graph::item_arena::with_item(self.object, |item| {
                item.tokens(local_data).render_as3()
            })
            .unwrap_or_default();
            return ItemTokens::literal_as3(&format!("new {object_toks}"));
        }
        let object_is_call = object_any.downcast_ref::<CallAvm2Item>().is_some()
            || object_any.downcast_ref::<CallPropertyAvm2Item>().is_some()
            || object_any.downcast_ref::<CallMethodAvm2Item>().is_some()
            || object_any.downcast_ref::<CallStaticAvm2Item>().is_some()
            || object_any.downcast_ref::<CallSuperAvm2Item>().is_some();
        let definition =
            object_any
                .downcast_ref::<GetPropertyAvm2Item>()
                .and_then(|get_property| {
                    let prop_rc = crate::graph::unit_arena::must_rc(get_property.property_name);
                    let fm = prop_rc.as_any().downcast_ref::<FullMultinameAvm2Item>()?;
                    get_definition_by_name_tokens(fm, local_data)
                });
        let object_toks: String = if let Some(definition) = definition {
            definition.render_as3()
        } else {
            let object_toks = crate::graph::item_arena::with_item(self.object, |item| {
                item.tokens(local_data).render_as3()
            })
            .unwrap_or_default();
            let parenthesize =
                crate::graph::item_arena::with_item(self.object, |item| item.get_precedence())
                    .unwrap_or_default()
                    > PRECEDENCE_PRIMARY
                    || object_is_call;
            if parenthesize {
                format!("({object_toks})")
            } else {
                object_toks
            }
        };
        // Java ConstructAVM2Item.appendTo (:121-124):
        // after the object (and spaceBeforeCallParenthesis,
        // which has no plain-core writer hook), an
        // InitVectorAVM2Item object returns without the
        // argument list.
        if object_any
            .downcast_ref::<super::init_vector_avm2_item::InitVectorAvm2Item>()
            .is_some()
        {
            return ItemTokens::literal_as3(&format!("new {object_toks}"));
        }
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
        ItemTokens::literal_as3(&format!("new {object_toks}({})", args_toks.join(",")))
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
        crate::graph::item_arena::with_item(self.object, |item| item.return_type(self.object))
            .unwrap_or_else(|| {
                crate::graph::item_arena::alloc_current(
                    crate::graph::type_item::TypeItem::unbounded_boxed(),
                )
            })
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
            .downcast_ref::<ConstructAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object, other_item.object)
                    && self.args.len() == other_item.args.len()
                    && self
                        .args
                        .iter()
                        .zip(other_item.args.iter())
                        .all(|(arg, other_arg)| objects_value_equals(*arg, *other_arg))
                    && match (&self.avm2.base.value, &other_item.avm2.base.value) {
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

impl Avm2Item for ConstructAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for ConstructAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
