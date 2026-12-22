// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.StringAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).
//! String escaping follows Java `Helper.escapeActionScriptString`
//! (ported inline; `Helper` itself lands with its own slice).

use std::any::Any;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::flash::abc::avm2::instructions::Avm2Instruction;

/// Escapes a string for ActionScript output (Java
/// `Helper.escapeActionScriptString`).
#[must_use]
pub fn escape_action_script_string(value: &str) -> String {
    let mut ret = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\n' => ret.push_str("\\n"),
            '\r' => ret.push_str("\\r"),
            '\t' => ret.push_str("\\t"),
            '\u{0008}' => ret.push_str("\\b"),
            '\u{000c}' => ret.push_str("\\f"),
            '\\' => ret.push_str("\\\\"),
            '"' => ret.push_str("\\\""),
            '\'' => ret.push_str("\\'"),
            c if (c as u32) < 32 => {
                use std::fmt::Write as _;
                let _ = write!(ret, "\\x{:02x}", c as u32);
            }
            c => ret.push(c),
        }
    }
    ret
}

/// Java `String.hashCode`.
#[must_use]
pub fn java_string_hash(value: &str) -> i32 {
    let mut hash: i32 = 0;
    for unit in value.encode_utf16() {
        hash = hash.wrapping_mul(31).wrapping_add(i32::from(unit));
    }
    hash
}

/// String value item (Java `StringAVM2Item`).
#[derive(Debug)]
pub struct StringAvm2Item {
    avm2: Avm2ItemBase,
    /// String value (Java `value`).
    pub value: String,
}

impl StringAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            value: self.value.clone(),
        }
    }
}

impl StringAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            value: self.value.clone(),
        }
    }
}

impl StringAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            value: value.into(),
        }
    }

    /// Java `hashCode()` (67-based over `String.hashCode`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        67 * 7 + java_string_hash(&self.value)
    }
}

impl GraphTargetItem for StringAvm2Item {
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
        // Genco write_quoted escaping (\u00XX controls,
        // no \' escape) replaces the hand escaper here;
        // the denoted string values are identical.
        ItemTokens::literal_as3(&crate::graph::item_tokens::quoted_string(&self.value).clone())
    }

    fn is_compile_time(&self) -> bool {
        true
    }

    fn get_result(&self) -> Option<EcmaValue> {
        Some(EcmaValue::Str(self.value.clone()))
    }

    // Java also overrides getResultAsNumber (cached parse);
    // the port trait has no such method — get_result covers it.

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::string()))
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
            .downcast_ref::<StringAvm2Item>()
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

impl Avm2Item for StringAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for StringAvm2Item {
    fn is_simple_value(&self) -> bool {
        true
    }
}

impl PartialEq for StringAvm2Item {
    fn eq(&self, other: &Self) -> bool {
        other.value == self.value
    }
}

impl Eq for StringAvm2Item {}

impl Hash for StringAvm2Item {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.java_hash_code().hash(state);
    }
}
