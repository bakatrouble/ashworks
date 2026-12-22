// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.action.model.DirectValueActionItem`:
//! a literal pushed value.
//!
//! Documented deviations:
//! - Java `Object value` ports as the [`PushValue`] enum
//!   (Java `Integer`/`Short`/`Byte` numeric wrappers map
//!   to the `Int(i64)` variant at read sites).
//! - `toSource` (AS2 source generation) is deferred with
//!   the `ActionSourceGenerator` slice.
//! - Highlight data on register printing is dropped
//!   (the port's highlight plumbing is deferred crate-wide).
//! - `IdentifiersDeobfuscation.printIdentifier` and the
//!   `Configuration.registerNameFormat` pattern keep the
//!   documented stand-ins (identity printing, `reg<N>`).
//! - A constant index outside the pool resolves to the
//!   empty string where Java would throw
//!   `IndexOutOfBoundsException` (the simplify paths must
//!   not panic on malformed pools; same stance as the
//!   AVM2 pool getters).
//! - `getAsLong` goes through the port `EcmaValue`
//!   number conversion (Java `EcmaScript.toNumberAs2`);
//!   constant-index values resolve through the pool
//!   string first, as Java's conversion of the pooled
//!   string would. Register values convert to 0.

use std::any::Any;
use std::hash::{Hash, Hasher};

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;

use super::action_item::{ActionItem, ActionItemBase};

mod hash;

use super::constant_pool::ConstantPool;
pub use hash::push_value_to_ecma;
use hash::{is_level_name, java_value_hash, push_value_to_number};

/// Direct literal value (Java `DirectValueActionItem`).
#[derive(Debug)]
pub struct DirectValueActionItem {
    action_item: ActionItemBase,
    /// Literal value (Java `value`).
    pub value: PushValue,
    /// Constant pool strings (Java `constants`, shared
    /// in Java). `Rc`-shared: immutable after construction,
    /// so item clones share the pool instead of copying
    /// every string per clone.
    pub constants: std::rc::Rc<[String]>,
    /// Value computed through a register once resolved
    /// (Java `computedRegValue`).
    pub computed_reg_value: Option<crate::graph::item_arena::ItemId>,
}

impl Clone for DirectValueActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            value: self.value.clone(),
            constants: self.constants.clone(),
            computed_reg_value: self.computed_reg_value,
        }
    }
}

/// Printed register name (Java
/// `IdentifiersDeobfuscation.printIdentifier(swf,
/// used, false, register.translate())`,
/// DirectValueActionItem.java:149-151/:175/:208;
/// SWF None + cloned used set — see
/// FindDefAVM2Item doc, 6e-97).
fn printed_register(
    register: &crate::flash::action::swf4::push::RegisterNumber,
    local_data: &LocalData,
) -> String {
    let mut used = local_data.used_deobfuscations.clone();
    crate::flash::identifiers_deobfuscation::print::print_identifier(
        None,
        &mut used,
        false,
        &register.translate(),
        &[],
    )
}

impl DirectValueActionItem {
    /// Constructs from a bare value (Java `(Object)`
    /// constructor).
    #[must_use]
    pub fn new_value(value: PushValue) -> Self {
        Self::new(None, None, 0, value, std::rc::Rc::default())
    }

    /// Constructs from a value and a pool (read-site
    /// shape used by push translation).
    #[must_use]
    pub fn new_with_pool(value: PushValue, constants: std::rc::Rc<[String]>) -> Self {
        Self::new(None, None, 0, value, constants)
    }

    /// Full constructor (Java `(instruction,
    /// lineStartIns, instructionPos, value, constants)`;
    /// `instructionPos` becomes the item position).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        instruction_pos: i32,
        value: PushValue,
        constants: std::rc::Rc<[String]>,
    ) -> Self {
        let mut action_item =
            ActionItemBase::with_precedence(instruction, line_start_ins, PRECEDENCE_PRIMARY);
        action_item.base.pos = instruction_pos;
        Self {
            action_item,
            value,
            constants,
            computed_reg_value: None,
        }
    }

    /// Resolves a constant index through the pool
    /// (Java `constants.get(index)`; empty when absent,
    /// see the module doc).
    #[must_use]
    pub fn resolve_constant(&self, index: i32) -> String {
        let index = usize::try_from(index).unwrap_or(usize::MAX);
        self.constants.get(index).cloned().unwrap_or_default()
    }

    /// Whether the value is a string or constant
    /// (Java `isString()`).
    #[must_use]
    pub fn is_string(&self) -> bool {
        matches!(self.value, PushValue::Str(_) | PushValue::Constant(_))
    }

    /// The string value when `isString` (Java
    /// `getAsString()`).
    #[must_use]
    pub fn get_as_string(&self) -> Option<String> {
        if !self.is_string() {
            return None;
        }
        match self.get_result() {
            Some(EcmaValue::Str(value)) => Some(value),
            _ => None,
        }
    }

    /// Pool attached as a [`ConstantPool`] view (the
    /// reader's pool object form).
    #[must_use]
    pub fn constant_pool(&self) -> ConstantPool {
        ConstantPool::new(self.constants.to_vec())
    }

    /// Unquoted rendering (Java `toStringNoQuotes` /
    /// `appendToNoQuotes`).
    /// Unquoted token form (Java `appendToNoQuotes`).
    #[must_use]
    pub fn tokens_no_quotes(
        &self,
        local_data: &LocalData,
    ) -> crate::graph::item_tokens::ItemTokens {
        crate::graph::item_tokens::ItemTokens::literal_as2(&self.to_string_no_quotes(local_data))
    }

    /// Unquoted string form (Java `toStringNoQuotes`).
    #[must_use]
    pub fn to_string_no_quotes(&self, local_data: &LocalData) -> String {
        match &self.value {
            PushValue::Str(value) => value.clone(),
            PushValue::Constant(index) => self.resolve_constant(index.index),
            PushValue::Register(register) => printed_register(register, local_data),
            other => push_value_to_ecma(other).to_string_value(),
        }
    }

    /// Java `toStringNoH(ConstantPool)` form.
    #[must_use]
    pub fn to_string_no_h(&self) -> String {
        match &self.value {
            PushValue::Constant(index) => self.resolve_constant(index.index),
            other => push_value_to_ecma(other).to_string_value(),
        }
    }

    /// Java `toString()` form (`"" + getResult()`).
    #[must_use]
    pub fn java_to_string(&self) -> String {
        match self.get_result() {
            Some(value) => value.to_string_value(),
            None => "null".to_string(),
        }
    }

    /// Java `hashCode()` (71-based mix of value hash,
    /// pool size and position; see module doc for the
    /// identity-hash stand-ins).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash: i32 = 7;
        hash = hash
            .wrapping_mul(71)
            .wrapping_add(java_value_hash(&self.value));
        hash = hash
            .wrapping_mul(71)
            .wrapping_add(i32::try_from(self.constants.len()).unwrap_or(i32::MAX));
        hash = hash
            .wrapping_mul(71)
            .wrapping_add(self.action_item.base.pos);
        hash
    }
}

impl SimpleValue for DirectValueActionItem {
    fn is_simple_value(&self) -> bool {
        // Java: non-register values are simple; registers
        // are simple when they name a well-known scope.
        match &self.value {
            PushValue::Register(register) => {
                let name = register.translate();
                matches!(
                    name.as_str(),
                    "_root" | "_parent" | "_global" | "this" | "super" | "arguments"
                ) || is_level_name(&name)
            }
            _ => true,
        }
    }
}

impl GraphTargetItem for DirectValueActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &crate::graph::graph_target_item::TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut crate::graph::graph_target_item::TargetBase {
        &mut self.action_item.base
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let body: String = match &self.value {
            PushValue::Str(text) => {
                let text = format!("\"{}\"", escape_action_script_string(text));
                ItemTokens::literal_as2(&text).render_as2()
            }
            PushValue::Constant(index) => {
                let text = format!(
                    "\"{}\"",
                    escape_action_script_string(&self.resolve_constant(index.index))
                );
                ItemTokens::literal_as2(&text).render_as2()
            }
            PushValue::Register(register) => {
                // Java records src-data (localName/regIndex)
                // and prints through appendWithData
                // (DirectValueActionItem.java:204-208; the
                // scoped write + snapshot is the Rc<RefCell>
                // src-data shape).
                {
                    let mut src_data = self.base().src_data_mut();
                    src_data.local_name = Some(register.translate());
                    src_data.reg_index = register.number;
                }
                let text = printed_register(register, local_data);
                ItemTokens::literal_as2(&text).render_as2()
            }
            other => {
                let text = push_value_to_ecma(other).to_string_value();
                ItemTokens::literal_as2(&text).render_as2()
            }
        };
        ItemTokens::literal_as2(&(body))
    }

    fn is_compile_time(&self) -> bool {
        // Java isCompileTime(Set): the computed-register
        // dependency walk only guards cycles; the result
        // depends on the literal kind alone.
        matches!(
            self.value,
            PushValue::Double(_)
                | PushValue::Float(_)
                | PushValue::Bool(_)
                | PushValue::Int(_)
                | PushValue::Null
                | PushValue::Str(_)
                | PushValue::Constant(_)
        )
    }

    fn is_variable_computed(&self) -> bool {
        self.computed_reg_value.is_some()
    }

    fn get_result(&self) -> Option<EcmaValue> {
        if let Some(computed) = &self.computed_reg_value {
            return crate::graph::item_arena::with_item(*computed, |item| item.get_result())
                .unwrap_or_default();
        }
        Some(match &self.value {
            PushValue::Constant(index) => EcmaValue::Str(self.resolve_constant(index.index)),
            other => push_value_to_ecma(other),
        })
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java (long)(double) EcmaScript.toNumberAs2 truncates the same way"
    )]
    fn get_as_long(&self) -> i64 {
        let number = match &self.value {
            PushValue::Constant(index) => self
                .resolve_constant(index.index)
                .trim()
                .parse::<f64>()
                .unwrap_or(f64::NAN),
            other => push_value_to_number(other),
        };
        number as i64
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(Self::new_value(self.value.clone())))
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<Self>() {
            Some(other_item) => {
                self.value == other_item.value
                    && self.constants == other_item.constants
                    && self.action_item.base.pos == other_item.action_item.base.pos
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<Self>() {
            Some(other_item) => {
                self.value == other_item.value && self.constants == other_item.constants
            }
            None => false,
        }
    }
}

impl ActionItem for DirectValueActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl Hash for DirectValueActionItem {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_i32(self.java_hash_code());
    }
}
