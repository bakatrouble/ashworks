// SPDX-License-Identifier: LGPL-3.0-or-later
//! Push-value data (`ConstantIndex`, `RegisterNumber`,
//! `PushValue` from Java `ActionPush`/`ConstantIndex`/
//! `RegisterNumber`): the wire value domain of AS1/2 push
//! actions, graph-layer data shared by the action item model
//! (the `ActionPush` action type itself stays in
//! `flash::action::swf4::push`).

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
            // Java writes type 8 (UI8) for index <= 255
            // (`ActionPush.MAX_CONSTANT_INDEX_TYPE8`), else
            // type 9 (UI16).
            Self::Constant(index) => {
                if index.index <= 255 {
                    2
                } else {
                    3
                }
            }
        }
    }
}
