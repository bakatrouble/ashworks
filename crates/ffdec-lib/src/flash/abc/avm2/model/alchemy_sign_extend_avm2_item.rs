//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.AlchemySignExtendAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};

/// Alchemy sign-extend item (Java `AlchemySignExtendAVM2Item`).
#[derive(Debug)]
pub struct AlchemySignExtendAvm2Item {
    avm2: Avm2ItemBase,
    /// Size (Java `size`).
    pub size: i32,
}

impl Clone for AlchemySignExtendAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            size: self.size,
        }
    }
}

impl AlchemySignExtendAvm2Item {
    /// Constructs the item (Java constructor; the value
    /// becomes the base `value`).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        value: crate::graph::item_arena::ItemId,
        size: i32,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new_with_value(
                instruction,
                line_start_ins,
                crate::graph::graph_target_item::PRECEDENCE_PRIMARY,
                Some(crate::graph::item_arena::alloc_current(
                    crate::graph::item_arena::clone_id(value),
                )),
            ),
            size,
        }
    }

    /// The extended value (Java base `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.avm2.base.value
    }

    /// Java `hashCode()` (`31`-based over the size).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        31 * 7 + self.size
    }
}

impl GraphTargetItem for AlchemySignExtendAvm2Item {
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

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let value_toks: String = self.get_value().map_or_default(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |value| {
                value.tokens(local_data).render_as3()
            })
            .unwrap_or_default()
        });
        let name = format!("si{}", self.size);
        ItemTokens::literal_as3(&format!("{name}({value_toks})"))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::int()))
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<AlchemySignExtendAvm2Item>()
            .is_some_and(|other_item| {
                other_item.size == self.size
                    && match (self.get_value(), other_item.get_value()) {
                        (None, None) => true,
                        (Some(a), Some(b)) => {
                            crate::graph::graph_target_item::objects_value_equals(
                                &**crate::graph::unit_arena::must_rc(a),
                                &**crate::graph::unit_arena::must_rc(b),
                            )
                        }
                        _ => false,
                    }
            })
    }
}

impl Avm2Item for AlchemySignExtendAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for AlchemySignExtendAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
