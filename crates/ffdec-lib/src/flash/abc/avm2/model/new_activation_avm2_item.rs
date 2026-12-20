//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.NewActivationAVM2Item`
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

/// New activation item (Java `NewActivationAVM2Item`).
#[derive(Debug)]
pub struct NewActivationAvm2Item {
    avm2: Avm2ItemBase,
    /// Activation slots (Java `slots`).
    pub slots: crate::graph::fast_hasher::FastHashMap<i32, Box<dyn GraphTargetItem>>,
}

impl Clone for NewActivationAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            slots: self
                .slots
                .iter()
                .map(|(k, v)| (*k, v.clone_box()))
                .collect(),
        }
    }
}

impl NewActivationAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(
                instruction,
                line_start_ins,
                crate::graph::graph_target_item::NOPRECEDENCE,
            ),
            slots: crate::graph::fast_hasher::fast_hash_map(),
        }
    }

    /// Java `hashCode()` (constant 7).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        7
    }
}

impl GraphTargetItem for NewActivationAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn tokens(&self, _local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as3::Tokens::new();
        out.append("§§newactivation()");
        ItemTokens::As3(out)
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        other
            .as_any()
            .downcast_ref::<NewActivationAvm2Item>()
            .is_some_and(|_other_item| true)
    }
}

impl Avm2Item for NewActivationAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for NewActivationAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
