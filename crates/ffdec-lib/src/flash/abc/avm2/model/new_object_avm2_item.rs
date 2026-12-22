// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.NewObjectAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! `getResult` ECMA object construction landed in
//! 6e-108.)

use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::ecma::object_type::ObjectType;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use super::name_value_pair::NameValuePair;

/// New-object item (Java `NewObjectAVM2Item`).
#[derive(Debug)]
pub struct NewObjectAvm2Item {
    avm2: Avm2ItemBase,
    /// Name-value pairs (Java `pairs`).
    pub pairs: Vec<crate::graph::item_arena::ItemId>,
}

impl NewObjectAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            pairs: self
                .pairs
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
        }
    }
}

impl NewObjectAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            pairs: self.pairs.clone(),
        }
    }
}

impl NewObjectAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        pairs: Vec<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            pairs,
        }
    }

    /// Java `hashCode()` (`67`-based over the pairs list
    /// hash; child hashes via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let pairs_hash: i32 = self.pairs.iter().fold(1, |acc, pair| {
            31 * acc
                + crate::graph::item_arena::with_item(*pair, |item| {
                    item.as_any()
                        .downcast_ref::<NameValuePair>()
                        .map_or(0, super::name_value_pair::NameValuePair::java_hash_code)
                })
                .unwrap_or_default()
        });
        67 * 3 + pairs_hash
    }
}

impl GraphTargetItem for NewObjectAvm2Item {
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
        for pair in &self.pairs {
            visitor.visit(*pair);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let single_line = self.pairs.len() < 2;
        // No new line before, as it may break return
        // clause (upstream #593).
        let pairs_toks: Vec<String> = self
            .pairs
            .iter()
            .map(|pair| {
                crate::graph::item_arena::with_item(*pair, |item| item.tokens(local_data))
                    .unwrap_or_default()
                    .render_as3()
            })
            .collect();
        if single_line {
            ItemTokens::literal_as3(&format!("{{{}}}", pairs_toks.join(",")))
        } else {
            ItemTokens::literal_as3(&format!("{{\n    {}\n}}", pairs_toks.join(", ")))
        }
    }

    fn is_compile_time(&self) -> bool {
        self.pairs.iter().all(|pair| {
            let pair_rc = crate::graph::unit_arena::must_rc(*pair);
            let Some(pair) = pair_rc.as_any().downcast_ref::<NameValuePair>() else {
                return false;
            };
            crate::graph::item_arena::with_item(pair.name, |item| item.is_compile_time())
                .unwrap_or_default()
                && pair.get_value().is_some_and(|__value_id| {
                    crate::graph::item_arena::with_item(__value_id, |item| {
                        crate::graph::graph_target_item::GraphTargetItem::is_compile_time(item)
                    })
                    .unwrap_or(false)
                })
        })
    }

    fn has_side_effect(&self) -> bool {
        self.pairs.iter().any(|pair| {
            crate::graph::item_arena::with_item(*pair, |item| item.has_side_effect())
                .unwrap_or_default()
        })
    }

    fn get_result(&self) -> Option<EcmaValue> {
        // Java NewObjectAVM2Item.getResult (:106-112):
        // attributes keyed by EcmaScript.toString(name
        // result) (null name -> "null"); a null value
        // result stores Null (Java HashMap null value).
        let mut attributes = std::collections::HashMap::new();
        for pair in &self.pairs {
            let pair_rc = crate::graph::unit_arena::must_rc(*pair);
            let Some(pair) = pair_rc.as_any().downcast_ref::<NameValuePair>() else {
                continue;
            };
            let key = crate::graph::item_arena::with_item(pair.name, |item| item.get_result())
                .unwrap_or_default()
                .map_or_else(|| "null".to_string(), |value| value.to_string_value());
            let value = pair
                .get_value()
                .and_then(|__value_id| {
                    crate::graph::item_arena::with_item(__value_id, |item| {
                        crate::graph::graph_target_item::GraphTargetItem::get_result(item)
                    })
                    .unwrap_or_default()
                })
                .unwrap_or(EcmaValue::Null);
            attributes.insert(key, value);
        }
        Some(EcmaValue::Object(Rc::new(ObjectType::new(attributes))))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::from_chain(
            crate::graph::dotted_chain::DottedChain::object(),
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
            .downcast_ref::<NewObjectAvm2Item>()
            .is_some_and(|other_item| {
                self.pairs.len() == other_item.pairs.len()
                    && self
                        .pairs
                        .iter()
                        .zip(other_item.pairs.iter())
                        .all(|(pair, other_pair)| objects_value_equals(*pair, *other_pair))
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

impl Avm2Item for NewObjectAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for NewObjectAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
