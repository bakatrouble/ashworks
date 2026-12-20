// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.IncrementAVM2Item`
//! (the dependency-set cycle guard of Java
//! `isCompileTime(Set)` has no port trait equivalent —
//! the port delegates to the wrapped value, as with
//! prior items).

use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_ADDITIVE, TargetBase, objects_value_equals,
};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};

/// Increment-by-1 item (Java `IncrementAVM2Item`).
#[derive(Debug, Clone)]
pub struct IncrementAvm2Item {
    avm2: Avm2ItemBase,
}

impl IncrementAvm2Item {
    /// Constructs the item (Java constructor; object in
    /// the base `value` field).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: Option<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new_with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_ADDITIVE,
                object,
            ),
        }
    }

    /// The incremented object (Java base `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<&dyn GraphTargetItem> {
        self.avm2.base.value.as_deref()
    }

    /// Whether the integer variant (`increment_i`) is in
    /// effect (Java `isInteger` via `IncrementIIns`).
    #[must_use]
    pub fn is_integer(&self) -> bool {
        self.instruction()
            .is_some_and(|instruction| instruction.definition.name == "increment_i")
    }

    /// Java `hashCode()` = 3.
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        3
    }
}

impl GraphTargetItem for IncrementAvm2Item {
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
        let integer = self.is_integer();
        let value = self.get_value();
        let value_type_is_int = value.is_some_and(|value| {
            let return_type = value.return_type();
            return_type
                .as_ref()
                .as_any()
                .downcast_ref::<TypeItem>()
                .is_some_and(|type_item| type_item.type_eq(&TypeItem::int()))
        });
        if integer {
            out.append("int(");
        }
        match value {
            Some(value) if integer && !value_type_is_int => {
                out.append("int(");
                out.append(value.tokens(local_data).into_as3());
                out.append(")");
            }
            Some(value) if value.get_precedence() > PRECEDENCE_ADDITIVE => {
                out.append("(");
                out.append(value.tokens(local_data).into_as3());
                out.append(")");
            }
            Some(value) => out.append(value.tokens(local_data).into_as3()),
            None => {}
        }
        out.append(" + 1");
        if integer {
            out.append(")");
        }
        ItemTokens::As3(out)
    }

    fn is_compile_time(&self) -> bool {
        self.get_value()
            .is_some_and(crate::graph::graph_target_item::GraphTargetItem::is_compile_time)
    }

    fn get_result(&self) -> Option<EcmaValue> {
        let value = self.get_value()?;
        if self.is_integer() {
            let base = value.get_result()?.to_int32();
            Some(EcmaValue::Number(f64::from(base.wrapping_add(1))))
        } else {
            Some(EcmaValue::Number(value.get_result()?.to_number() + 1.0))
        }
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        if self.is_integer() {
            Box::new(TypeItem::int())
        } else {
            Box::new(TypeItem::number())
        }
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        other
            .as_any()
            .downcast_ref::<IncrementAvm2Item>()
            .is_some_and(|other_item| {
                self.is_integer() == other_item.is_integer()
                    && match (self.get_value(), other_item.get_value()) {
                        (None, None) => true,
                        (Some(a), Some(b)) => objects_value_equals(a, b),
                        _ => false,
                    }
            })
    }
}

impl Avm2Item for IncrementAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for IncrementAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
