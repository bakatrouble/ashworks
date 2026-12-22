// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.ApplyTypeAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`; the
//! Java `toString()` convenience form is not ported —
//! printing goes through `appendTo`/`format!` via the
//! writer in the port).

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

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};
use super::null_avm2_item::NullAvm2Item;

/// Generic type application item (Java
/// `ApplyTypeAVM2Item`).
#[derive(Debug)]
pub struct ApplyTypeAvm2Item {
    avm2: Avm2ItemBase,
    /// Applied-to object (Java `object`).
    pub object: crate::graph::item_arena::ItemId,
    /// Type parameters (Java `params`).
    pub params: Vec<crate::graph::item_arena::ItemId>,
}

impl ApplyTypeAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: arena.copy_subtree(self.object),
            params: self
                .params
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
        }
    }
}

impl ApplyTypeAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object,
            params: self.params.clone(),
        }
    }
}

impl ApplyTypeAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: crate::graph::item_arena::ItemId,
        params: Vec<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            object,
            params,
        }
    }

    /// Java `hashCode()` (`79`-based over object and
    /// params; child hashes via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 3;
        hash =
            79 * hash + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.object)));
        let params_hash: i32 = self.params.iter().fold(1, |acc, param| {
            31 * acc + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(*param)))
        });
        hash = 79 * hash + params_hash;
        hash
    }
}

impl GraphTargetItem for ApplyTypeAvm2Item {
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
        for param in &self.params {
            visitor.visit(*param);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let params_toks: Vec<String> = self
            .params
            .iter()
            .map(|param| {
                if crate::graph::unit_arena::must_rc(*param)
                    .as_any()
                    .downcast_ref::<NullAvm2Item>()
                    .is_some()
                {
                    "*".to_string()
                } else {
                    crate::graph::item_arena::with_item(*param, |item| {
                        item.tokens(local_data).render_as3()
                    })
                    .unwrap_or_default()
                }
            })
            .collect();
        let suffix: String = (if self.params.is_empty() {
            None
        } else {
            Some(format!(".<{}>", params_toks.join(",")))
        })
        .unwrap_or_default();
        ItemTokens::literal_as3(&format!(
            "{}{suffix}",
            crate::graph::item_arena::with_item(self.object, |item| item.tokens(local_data))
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
            .downcast_ref::<ApplyTypeAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object, other_item.object)
                    && self.params.len() == other_item.params.len()
                    && self
                        .params
                        .iter()
                        .zip(other_item.params.iter())
                        .all(|(param, other_param)| objects_value_equals(*param, *other_param))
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

impl Avm2Item for ApplyTypeAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for ApplyTypeAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
