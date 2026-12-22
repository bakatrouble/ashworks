// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.NewArrayAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! `getResult` ECMA array construction landed in
//! 6e-108; `simplify` empty-coerce identity is the port
//! trait default shape via `simplify` override below).

use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::ecma::array_type::ArrayType;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};

/// New-array item (Java `NewArrayAVM2Item`).
#[derive(Debug)]
pub struct NewArrayAvm2Item {
    avm2: Avm2ItemBase,
    /// Element values (Java `values`).
    pub values: Vec<crate::graph::item_arena::ItemId>,
}

impl NewArrayAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            values: self
                .values
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
        }
    }
}

impl NewArrayAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            values: self.values.clone(),
        }
    }
}

impl NewArrayAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        values: Vec<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            values,
        }
    }

    /// Java `hashCode()` (`73`-based over the values
    /// list hash; child hashes via `objects_hash_code`,
    /// see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let values_hash: i32 = self.values.iter().fold(1, |acc, value| {
            31 * acc + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(*value)))
        });
        73 * 5 + values_hash
    }
}

impl GraphTargetItem for NewArrayAvm2Item {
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
        for value in &self.values {
            visitor.visit(*value);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let values_toks: Vec<String> = self
            .values
            .iter()
            .map(|value| {
                crate::graph::item_arena::with_item(*value, |item| {
                    item.tokens(local_data).render_as3()
                })
                .unwrap_or_default()
            })
            .collect();
        ItemTokens::literal_as3(&format!("[{}]", values_toks.join(",")))
    }

    fn is_compile_time(&self) -> bool {
        self.values.iter().all(|value| {
            crate::graph::item_arena::with_item(*value, |item| item.is_compile_time())
                .unwrap_or_default()
        })
    }

    fn has_side_effect(&self) -> bool {
        self.values.iter().any(|value| {
            crate::graph::item_arena::with_item(*value, |item| item.has_side_effect())
                .unwrap_or_default()
        })
    }

    fn get_result(&self) -> Option<EcmaValue> {
        // Java NewArrayAVM2Item.getResult (:83-93): any
        // null element result voids the whole result.
        let mut values = Vec::with_capacity(self.values.len());
        for item in &self.values {
            values.push(
                crate::graph::item_arena::with_item(*item, |i| i.get_result())
                    .unwrap_or_default()?,
            );
        }
        Some(EcmaValue::Array(Rc::new(ArrayType::new(values))))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::from_chain(
            crate::graph::dotted_chain::DottedChain::array(),
        )))
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn simplify(
        &self,
        implicit_coerce: &str,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        if implicit_coerce.is_empty() {
            return self_id;
        }
        GraphTargetItem::simplify(self, implicit_coerce, self_id)
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<NewArrayAvm2Item>()
            .is_some_and(|other_item| {
                self.values.len() == other_item.values.len()
                    && self
                        .values
                        .iter()
                        .zip(other_item.values.iter())
                        .all(|(value, other_value)| objects_value_equals(*value, *other_value))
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

impl Avm2Item for NewArrayAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for NewArrayAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
