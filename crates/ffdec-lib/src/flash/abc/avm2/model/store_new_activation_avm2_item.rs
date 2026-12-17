//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.StoreNewActivationAVM2Item`
//! (`toSource` has no Java counterpart here; the `HighlightData` registration has no plain-core writer hook, so `append_to` prints nothing, as in Java.)

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};

/// Store-new-activation marker item (Java `StoreNewActivationAVM2Item`).
#[derive(Debug)]
pub struct StoreNewActivationAvm2Item {
    avm2: Avm2ItemBase,
    /// Register index (Java `regIndex`).
    pub reg_index: i32,
}

impl Clone for StoreNewActivationAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            reg_index: self.reg_index,
        }
    }
}

impl StoreNewActivationAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        reg_index: i32,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(
                instruction,
                line_start_ins,
                crate::graph::graph_target_item::PRECEDENCE_PRIMARY,
            ),
            reg_index,
        }
    }
}

impl GraphTargetItem for StoreNewActivationAvm2Item {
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

    fn append_to(&self, writer: &mut GraphTextWriter, _local_data: &LocalData) {
        // Java StoreNewActivationAVM2Item.appendTo
        // (:63-68): registers HighlightData with
        // activationRegIndex via addCurrentMethodData
        // (plain-core base no-op, 6e-101); nothing is
        // printed, as in Java.
        let data = crate::flash::helpers::hilight::highlight_data::HighlightData {
            activation_reg_index: self.reg_index,
            ..Default::default()
        };
        writer.add_current_method_data(data);
    }

    fn is_empty(&self) -> bool {
        true
    }

    fn needs_semicolon(&self) -> bool {
        false
    }

    fn needs_new_line(&self) -> bool {
        false
    }

    fn has_return_value(&self) -> bool {
        false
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
            .downcast_ref::<StoreNewActivationAvm2Item>()
            .is_some_and(|other_item| other_item.reg_index == self.reg_index)
    }
}

impl Avm2Item for StoreNewActivationAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for StoreNewActivationAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
