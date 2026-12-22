// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.IntegerValueAVM2Item`
//! (`detectFormat` color/time formatting included;
//! `Configuration.smartNumberFormatting` assumed enabled —
//! the FFDec shipped default; documented stand-in until the
//! Configuration port lands. `toSource` deferred with
//! `AVM2SourceGenerator`.)

use std::any::Any;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_MULTIPLICATIVE, PRECEDENCE_PRIMARY, TargetBase,
};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::integer_value_type_item::IntegerValueTypeItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use super::number_value_avm2_item::NumberValueAvm2Item;
use crate::flash::abc::avm2::instructions::Avm2Instruction;

/// Smart number formatting assumed enabled (see module doc).
const SMART_NUMBER_FORMATTING: bool = true;

/// Integer value item (Java `IntegerValueAVM2Item`).
#[derive(Debug)]
pub struct IntegerValueAvm2Item {
    avm2: Avm2ItemBase,
    /// Integer value (Java `value`).
    pub value: i32,
    formatted: String,
}

impl IntegerValueAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            value: self.value,
            formatted: self.formatted.clone(),
        }
    }
}

impl IntegerValueAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            value: self.value,
            formatted: self.formatted.clone(),
        }
    }
}

impl IntegerValueAvm2Item {
    /// Constructs the item (Java constructor + `detectFormat`).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        value: i32,
    ) -> Self {
        let mut item = Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            value,
            formatted: String::new(),
        };
        item.detect_format();
        item
    }

    /// Formats the value (Java `detectFormat`).
    pub fn detect_format(&mut self) {
        self.avm2.base.precedence = PRECEDENCE_PRIMARY;
        let value = self.value;
        if SMART_NUMBER_FORMATTING {
            if value >= 256 {
                let int_val = value & 0xff_ffff;
                let r = (int_val >> 16) & 0xff;
                let g = (int_val >> 8) & 0xff;
                let b = int_val & 0xff;
                if (r == b && b == g)
                    || (((int_val & 0x0f_0000) == 0 || (int_val & 0x0f_0000) == 0x0f_0000)
                        && ((int_val & 0x0000_0f00) == 0 || (int_val & 0x0000_0f00) == 0x0000_0f00)
                        && (int_val.trailing_zeros() >= 4
                            || (int_val & 0x0000_000f) == 0x0000_000f))
                    || ((((int_val & 0xf0_0000) >> 20) == ((int_val & 0x0f_0000) >> 16))
                        && (((int_val & 0x0000_f000) >> 12) == ((int_val & 0x0000_0f00) >> 8))
                        && (((int_val & 0x0000_00f0) >> 4) == (int_val & 0x0000_000f)))
                {
                    self.formatted = format!("0x{value:x}");
                    return;
                }
            }

            let mut value2 = i64::from(value);
            if value2 > 0 && value2 % 60 == 0 {
                let mut thousand_count = 0;
                value2 /= 60;
                let mut is_hour = false;
                let mut is_day = false;
                if value2 % 60 == 0 {
                    value2 /= 60;
                    is_hour = true;
                    if value2 % 24 == 0 {
                        value2 /= 24;
                        is_day = true;
                    }
                }
                while thousand_count < 3 {
                    if value2 % 1000 == 0 {
                        thousand_count += 1;
                        value2 /= 1000;
                    } else {
                        break;
                    }
                }
                if value2 < 1000 {
                    let mut factors: Vec<i64> = Vec::new();
                    if value2 > 1 {
                        factors.push(value2);
                    }
                    if is_day {
                        factors.push(24);
                    }
                    if is_hour {
                        factors.push(60);
                    }
                    factors.push(60);
                    factors.extend(std::iter::repeat_n(
                        1000,
                        usize::try_from(thousand_count).unwrap_or_default(),
                    ));
                    let parts: Vec<String> = factors
                        .iter()
                        .map(std::string::ToString::to_string)
                        .collect();
                    self.avm2.base.precedence = PRECEDENCE_MULTIPLICATIVE;
                    self.formatted = parts.join(" * ");
                    return;
                }
            }
        }
        self.formatted = value.to_string();
    }

    /// Java `hashCode()` (79-based, value mixed).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        79 * 3 + self.value
    }
}

impl IntegerValueTypeItem for IntegerValueAvm2Item {
    fn int_value(&self) -> i32 {
        self.value
    }
}

impl GraphTargetItem for IntegerValueAvm2Item {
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

    fn tokens(&self, _local_data: &LocalData) -> ItemTokens {
        ItemTokens::literal_as3(&self.formatted)
    }

    fn is_compile_time(&self) -> bool {
        true
    }

    fn get_result(&self) -> Option<EcmaValue> {
        Some(EcmaValue::Number(f64::from(self.value)))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::int()))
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
            .downcast_ref::<IntegerValueAvm2Item>()
            .is_some_and(|other_item| other_item.value == self.value)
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

impl Avm2Item for IntegerValueAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl NumberValueAvm2Item for IntegerValueAvm2Item {}

impl SimpleValue for IntegerValueAvm2Item {
    fn is_simple_value(&self) -> bool {
        true
    }
}

impl PartialEq for IntegerValueAvm2Item {
    fn eq(&self, other: &Self) -> bool {
        other.value == self.value
    }
}

impl Eq for IntegerValueAvm2Item {}

impl Hash for IntegerValueAvm2Item {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.java_hash_code().hash(state);
    }
}
