//! AVM1 pcode IR: `Actions`, `Action`, `PushValue`.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2_pcode/pcode.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): split from the single upstream file (types here, stack-delta impl and Display impls in submodules); bodies unchanged.

mod display;
mod stack_delta;

use indexmap::IndexMap;
use serde::Serialize;

#[derive(Debug, PartialEq, Serialize, Clone)]
pub struct Actions {
    pub actions: Vec<Action>,
    pub label_positions: IndexMap<String, usize>,
}

impl Actions {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            actions: vec![],
            label_positions: IndexMap::new(),
        }
    }

    pub fn push(&mut self, action: Action) {
        self.actions.push(action);
    }

    pub fn push_label(&mut self, label: String) {
        self.label_positions.insert(label, self.actions.len());
    }

    #[must_use]
    pub fn actions(&self) -> &[Action] {
        &self.actions
    }

    #[must_use]
    pub fn label_positions(&self) -> &IndexMap<String, usize> {
        &self.label_positions
    }

    pub fn replace_action(&mut self, index: usize, action: Action) {
        self.actions[index] = action;
    }

    pub fn last_mut(&mut self) -> Option<&mut Action> {
        self.actions.last_mut()
    }

    #[must_use]
    pub fn has_dangling_label(&self) -> bool {
        let current_pos = self.actions.len();
        self.label_positions.values().any(|p| *p == current_pos)
    }

    pub fn append(&mut self, mut other: Actions) {
        let offset = self.actions.len();
        self.actions.append(&mut other.actions);
        for (label, pos) in other.label_positions {
            self.label_positions.insert(label, pos + offset);
        }
    }
}
#[derive(Debug, PartialEq, Serialize, Clone)]
pub struct FunctionParam {
    pub name: String,
    pub register: u8,
}

#[derive(Debug, PartialEq, Serialize, Clone)]
pub enum Action {
    Add,
    Add2,
    And,
    AsciiToChar,
    BitAnd,
    BitLShift,
    BitOr,
    BitRShift,
    BitURShift,
    BitXor,
    Call,
    CallFunction,
    CallMethod,
    CastOp,
    CharToAscii,
    CloneSprite,
    ConstantPool(Vec<String>),
    Decrement,
    DefineFunction {
        name: String,
        params: Vec<String>,
        actions: Actions,
    },
    DefineFunction2 {
        name: String,
        params: Vec<FunctionParam>,
        actions: Actions,
        register_count: u8,
        preload_this: bool,
        suppress_this: bool,
        preload_arguments: bool,
        suppress_arguments: bool,
        preload_super: bool,
        suppress_super: bool,
        preload_root: bool,
        preload_parent: bool,
        preload_global: bool,
    },
    DefineLocal,
    DefineLocal2,
    Delete,
    Delete2,
    Divide,
    End,
    EndDrag,
    Enumerate,
    Enumerate2,
    Equals,
    Equals2,
    Extends,
    GetMember,
    GetProperty,
    GetTime,
    GetUrl {
        url: String,
        target: String,
    },
    GetUrl2 {
        load_variables: bool,
        load_target: bool,
        method: u8,
    },
    GetVariable,
    GotoFrame(u16),
    GotoFrame2 {
        scene_bias: u16,
        play: bool,
    },
    GotoLabel(String),
    Greater,
    If(String),
    ImplementsOp,
    Increment,
    InitArray,
    InitObject,
    InstanceOf,
    Jump(String),
    Less,
    Less2,
    MBAsciiToChar,
    MBCharToAscii,
    MBStringExtract,
    MBStringLength,
    Modulo,
    Multiply,
    NewMethod,
    NewObject,
    NextFrame,
    Not,
    Or,
    Play,
    Pop,
    PrevFrame,
    Push(Vec<PushValue>),
    PushDuplicate,
    RandomNumber,
    RemoveSprite,
    Return,
    SetMember,
    SetProperty,
    SetTarget(String),
    SetTarget2,
    SetVariable,
    StackSwap,
    StartDrag,
    Stop,
    StopSounds,
    StoreRegister(u8),
    StrictEquals,
    StringAdd,
    StringEquals,
    StringExtract,
    StringGreater,
    StringLength,
    StringLess,
    Subtract,
    TargetPath,
    Throw,
    ToInteger,
    ToNumber,
    ToString,
    ToggleQuality,
    Trace,
    Try {
        try_body: Actions,
        catch_body: Option<(CatchTarget, Actions)>,
        finally_body: Option<Actions>,
    },
    TypeOf,
    WaitForFrame {
        frame: u16,
        skip_count: u8,
    },
    WaitForFrame2 {
        skip_count: u8,
    },
    With(Actions),
}

#[derive(Debug, PartialEq, Serialize, Clone)]
pub enum CatchTarget {
    Variable(String),
    Register(u8),
}

#[derive(Debug, PartialEq, Serialize, Clone)]
pub enum PushValue {
    Null,
    Undefined,
    String(String),
    Integer(i32),
    Float(f64),
    True,
    False,
    Register(u8),
    Constant(u16),
}

impl From<bool> for PushValue {
    fn from(b: bool) -> Self {
        if b { PushValue::True } else { PushValue::False }
    }
}

impl From<i32> for PushValue {
    fn from(i: i32) -> Self {
        PushValue::Integer(i)
    }
}

impl From<f64> for PushValue {
    fn from(f: f64) -> Self {
        PushValue::Float(f)
    }
}

impl From<&str> for PushValue {
    fn from(s: &str) -> Self {
        PushValue::String(s.to_string())
    }
}

impl From<String> for PushValue {
    fn from(s: String) -> Self {
        PushValue::String(s)
    }
}

impl From<f32> for PushValue {
    fn from(f: f32) -> Self {
        PushValue::Float(f64::from(f))
    }
}
