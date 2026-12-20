// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.EscapeXElemAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! Java `equals` casts the other operand to
//! `GraphTargetItem` and compares only the wrapped
//! value, so the two escape items can equal each
//! other — ported as written.)

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use super::escape_x_attr_avm2_item::EscapeXAttrAvm2Item;

/// EscapeXElemAVM2Item item (Java `EscapeXElemAVM2Item`).
#[derive(Debug, Clone)]
pub struct EscapeXElemAvm2Item {
    avm2: Avm2ItemBase,
}

impl EscapeXElemAvm2Item {
    /// Constructs the item (Java constructor; the
    /// expression becomes the base `value`).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        expression: Box<dyn GraphTargetItem>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new_with_value(
                instruction,
                line_start_ins,
                NOPRECEDENCE,
                Some(expression),
            ),
        }
    }

    /// The wrapped expression (Java base `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<&dyn GraphTargetItem> {
        self.avm2.base.value.as_deref()
    }

    /// Java `hashCode()` (constant 3).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        3
    }
}

impl GraphTargetItem for EscapeXElemAvm2Item {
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

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as3::Tokens::new();
        out.append("{");
        if let Some(value) = self.get_value() {
            out.append(value.tokens(local_data).into_as3());
        }
        out.append("}");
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
        // Java: `(GraphTargetItem) obj` cast, then value
        // comparison — cross-class equality included.
        let other_value = other
            .as_any()
            .downcast_ref::<EscapeXElemAvm2Item>()
            .and_then(|item| item.get_value())
            .map(|value| value as &dyn GraphTargetItem)
            .or_else(|| {
                other
                    .as_any()
                    .downcast_ref::<EscapeXAttrAvm2Item>()
                    .and_then(|item| item.get_value())
                    .map(|value| value as &dyn GraphTargetItem)
            });
        match (self.get_value(), other_value) {
            (None, None) => true,
            (Some(a), Some(b)) => crate::graph::graph_target_item::objects_value_equals(a, b),
            _ => false,
        }
    }
}

impl Avm2Item for EscapeXElemAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for EscapeXElemAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
