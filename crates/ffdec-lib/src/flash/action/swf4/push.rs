// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `flash/action/swf4/ActionPush.java`,
//! `ConstantIndex.java` and `RegisterNumber.java`
//! (split of the `swf4` package module for the <400-line
//! layout limit; mapping recorded in the port map).
//!
//! Documented deviations: `translate` (model items),
//! `execute`, ASM export and FlasmLexer construction are
//! deferred to later slices (see `action` module doc).
//! Java `List<Object>` push values port as the
//! [`PushValue`] enum (Java null/undefined singletons,
//! `RegisterNumber`, `ConstantIndex` wrappers).

use std::any::Any;

use crate::flash::base_local_data::BaseLocalData;
use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

use super::super::action::{Action, ActionBase, UTF8_CHARSET};

/// Constant-pool index wrapper (Java `ConstantIndex`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstantIndex {
    /// Pool index (Java `index`).
    pub index: i32,
}

impl ConstantIndex {
    /// Constructs the wrapper (Java constructor).
    #[must_use]
    pub fn new(index: i32) -> Self {
        Self { index }
    }
}

/// Register-number wrapper (Java `RegisterNumber`).
/// Java `equals` compares only `number` (the resolved
/// `name` is ignored); the port's `PartialEq` matches.
#[derive(Debug, Clone, Eq)]
pub struct RegisterNumber {
    /// Register number (Java `number`).
    pub number: i32,
    /// Resolved name once known (Java `name`, default
    /// null; identifier deobfuscation slice).
    pub name: Option<String>,
}

impl PartialEq for RegisterNumber {
    fn eq(&self, other: &Self) -> bool {
        self.number == other.number
    }
}

impl RegisterNumber {
    /// Constructs the wrapper (Java constructor).
    #[must_use]
    pub fn new(number: i32) -> Self {
        Self { number, name: None }
    }

    /// Resolved register name (Java `translate()`:
    /// the `name` when set, else the formatted
    /// `reg<N>` stand-in for the
    /// `Configuration.registerNameFormat` pattern,
    /// as in the AVM2 `localRegName` stand-in).
    #[must_use]
    pub fn translate(&self) -> String {
        match &self.name {
            Some(name) if !name.is_empty() => name.clone(),
            _ => format!("reg{}", self.number),
        }
    }
}

/// One pushed value (Java `Object` entries of
/// `ActionPush.values`; wire types 0-9 per
/// `readSingleValue`).
#[derive(Debug, Clone, PartialEq)]
pub enum PushValue {
    /// Type 0: string.
    Str(String),
    /// Type 1: float.
    Float(f32),
    /// Type 2: null.
    Null,
    /// Type 3: undefined.
    Undefined,
    /// Type 4: register.
    Register(RegisterNumber),
    /// Type 5: boolean.
    Bool(bool),
    /// Type 6: double.
    Double(f64),
    /// Type 7: integer (Java `Long` from `readSI32`).
    Int(i64),
    /// Types 8/9: constant-pool index.
    Constant(ConstantIndex),
}

impl PushValue {
    /// Encoded byte length including the type byte
    /// (Java `getValueContentBytesLength`; strings are
    /// UTF-8 under the port charset stand-in).
    #[must_use]
    pub fn content_bytes_length(&self) -> i32 {
        match self {
            Self::Str(value) => i32::try_from(value.len() + 2).unwrap_or(i32::MAX),
            Self::Float(_) | Self::Int(_) => 5,
            Self::Null | Self::Undefined => 1,
            Self::Register(_) | Self::Bool(_) => 2,
            Self::Double(_) => 9,
            // Java writes type 8 (UI8) for index <= 255,
            // else type 9 (UI16).
            Self::Constant(index) => {
                if index.index <= ActionPush::MAX_CONSTANT_INDEX_TYPE8 {
                    2
                } else {
                    3
                }
            }
        }
    }
}

/// Push action (Java `ActionPush`).
#[derive(Debug, Clone)]
pub struct ActionPush {
    /// Shared action state.
    pub base: ActionBase,
    /// Pushed values (Java `values`). `Rc`-shared: immutable
    /// after parse, so item clones share the list instead
    /// of heap-copying every string per clone.
    pub values: std::rc::Rc<[PushValue]>,
    /// Replacement values once computed (Java
    /// `replacement`, default null).
    pub replacement: Option<std::rc::Rc<[PushValue]>>,
    /// Constant pool strings (Java `constantPool`,
    /// `ConstantPoolAwareAction`; filled by the reader
    /// when a pool is known).
    pub constant_pool: Option<std::rc::Rc<[String]>>,
}

impl ActionPush {
    /// Largest index encoded as type 8 (Java
    /// `MAX_CONSTANT_INDEX_TYPE8`).
    pub const MAX_CONSTANT_INDEX_TYPE8: i32 = 255;

    /// Reads one push value (Java static
    /// `readSingleValue`); unknown types yield `None`
    /// (Java `null`, skipped by the caller).
    pub fn read_single_value(
        sis: &mut SwfInputStream<'_>,
    ) -> Result<Option<PushValue>, EndOfStreamException> {
        let value_type = sis.read_ui8()?;
        let value = match value_type {
            0 => PushValue::Str(sis.read_string()?),
            1 => PushValue::Float(sis.read_float()?),
            2 => PushValue::Null,
            3 => PushValue::Undefined,
            4 => PushValue::Register(RegisterNumber::new(sis.read_ui8()?)),
            5 => PushValue::Bool(sis.read_ui8()? != 0),
            6 => PushValue::Double(sis.read_double()?),
            7 => PushValue::Int(sis.read_si32()?),
            8 => PushValue::Constant(ConstantIndex::new(sis.read_ui8()?)),
            9 => PushValue::Constant(ConstantIndex::new(sis.read_ui16()?)),
            _ => return Ok(None),
        };
        Ok(Some(value))
    }

    /// Reads the action (Java `(actionLength, sis)`
    /// constructor: values until the payload end).
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
    ) -> Result<Self, EndOfStreamException> {
        let pos_after = sis.get_pos() + i64::from(action_length);
        let mut values = Vec::new();
        while sis.get_pos() < pos_after {
            if let Some(value) = Self::read_single_value(sis)? {
                values.push(value);
            }
        }
        Ok(Self {
            base: ActionBase::new(0x96, action_length, UTF8_CHARSET),
            values: std::rc::Rc::from(values),
            replacement: None,
            constant_pool: None,
        })
    }

    /// Effective values (Java `replacement ?? values`
    /// in `getContentBytesLength`).
    #[must_use]
    pub fn effective_values(&self) -> &[PushValue] {
        self.replacement.as_deref().unwrap_or(&self.values)
    }
}

impl Action for ActionPush {
    fn action_base(&self) -> &ActionBase {
        &self.base
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn clone_box(&self) -> Box<dyn Action> {
        Box::new(self.clone())
    }

    fn action_execute(
        &self,
        lda: &mut crate::flash::action::local_data_area::LocalDataArea,
    ) -> bool {
        crate::flash::action::execute::execute_action(self, lda)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn content_bytes_length(&self) -> i32 {
        self.effective_values()
            .iter()
            .map(PushValue::content_bytes_length)
            .sum()
    }

    fn action_stack_push_count(
        &self,
        _local_data: &dyn BaseLocalData,
        _stack: &TranslateStack,
    ) -> i32 {
        // Java: values.size() (not the replacement).
        i32::try_from(self.values.len()).unwrap_or(i32::MAX)
    }

    fn action_translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        _static_operation: i32,
        _path: &str,
    ) {
        super::translate::push::translate_push(self, local_data, stack, output);
    }
}
