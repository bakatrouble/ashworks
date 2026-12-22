// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.RegExpAvm2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`; the
//! ecma `Callable` `call`/`exec`/`test` evaluation is
//! deferred with the ecma runtime slice. The
//! `Configuration.useRegExprLiteral` gate is assumed at
//! its shipped default `true`, as with the sibling
//! `Helper.formatAddress` assumption.)

use std::any::Any;
use std::fmt::Write as _;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use super::string_avm2_item::escape_action_script_string;

/// Regular-expression item (Java `RegExpAvm2Item`).
#[derive(Debug)]
pub struct RegExpAvm2Item {
    avm2: Avm2ItemBase,
    /// Pattern (Java `pattern`).
    pub pattern: String,
    /// Modifier (Java `modifier`).
    pub modifier: String,
}

impl RegExpAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            pattern: self.pattern.clone(),
            modifier: self.modifier.clone(),
        }
    }
}

impl RegExpAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            pattern: self.pattern.clone(),
            modifier: self.modifier.clone(),
        }
    }
}

impl RegExpAvm2Item {
    /// Constructs the item (Java constructor, parameter
    /// order preserved).
    #[must_use]
    pub fn new(
        pattern: String,
        modifier: String,
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            pattern,
            modifier,
        }
    }

    /// Java `hashCode()` (`89`-based over pattern and
    /// modifier).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 89 * 7 + super::string_avm2_item::java_string_hash(&self.pattern);
        hash = 89 * hash + super::string_avm2_item::java_string_hash(&self.modifier);
        hash
    }
}

/// Escapes a regular-expression string for literal
/// printing (Java `escapeRegExpString`); `None` when the
/// pattern cannot be a literal (unescaped `/`, trailing
/// backslash).
#[must_use]
pub fn escape_reg_exp_string(text: &str) -> Option<String> {
    let mut ret = String::with_capacity(text.len());
    let mut escape = false;
    for c in text.chars() {
        if c == '/' {
            if !escape {
                return None;
            }
            ret.push('/');
        } else if c == '\\' {
            ret.push('\\');
            escape = true;
            continue;
        } else if c == '\n' {
            ret.push_str("\\n");
        } else if c == '\r' {
            ret.push_str("\\r");
        } else if c == '\t' {
            ret.push_str("\\t");
        } else if c == '\u{8}' {
            ret.push_str("\\b");
        } else if c == '\u{c}' {
            ret.push_str("\\f");
        } else if (c as u32) < 32 {
            // Java Helper.byteToHex((byte) c): lowercase
            // two-digit hex of the low byte.
            let byte = c as u8;
            let _ = write!(ret, "\\x{byte:02x}");
        } else {
            ret.push(c);
        }
        escape = false;
    }
    if escape {
        return None;
    }
    Some(ret)
}

impl GraphTargetItem for RegExpAvm2Item {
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
        if let Some(escaped) = escape_reg_exp_string(&self.pattern)
            && !escaped.is_empty()
            && !escaped.starts_with('*')
        {
            let text = format!("/{escaped}/{}", self.modifier);
            return ItemTokens::literal_as3(&text);
        }
        let pattern_text = format!("\"{}\"", escape_action_script_string(&self.pattern));
        let modifier_toks: String = (if self.modifier.is_empty() {
            None
        } else {
            let modifier_text = format!("\"{}\"", self.modifier);
            Some(format!(",{modifier_text}"))
        })
        .unwrap_or_default();
        ItemTokens::literal_as3(&format!("new RegExp({pattern_text}{modifier_toks})"))
    }

    fn is_compile_time(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::from_name(Some("RegExp"))))
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<RegExpAvm2Item>()
            .is_some_and(|other_item| {
                other_item.pattern == self.pattern && other_item.modifier == self.modifier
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

impl Avm2Item for RegExpAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for RegExpAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
