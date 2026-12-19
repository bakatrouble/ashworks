//! `Action::stack_delta` (AVM1 stack accounting).
//!
//! Derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2_pcode/pcode.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): split from
//! `pcode.rs`; identical-value match arms merged (no behavior
//! change — same delta per action).

use super::Action;

impl Action {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "push arity fits i32 in practice (upstream)"
    )]
    #[expect(
        clippy::cast_possible_wrap,
        reason = "push arity fits i32 in practice (upstream)"
    )]
    #[must_use]
    pub fn stack_delta(&self) -> i32 {
        match self {
            Action::Add
            | Action::Add2
            | Action::And
            | Action::BitAnd
            | Action::BitLShift
            | Action::BitOr
            | Action::BitRShift
            | Action::BitURShift
            | Action::BitXor
            | Action::Call
            | Action::CastOp
            | Action::DefineLocal2
            | Action::Delete2
            | Action::Divide
            | Action::Equals
            | Action::Equals2
            | Action::GetMember
            | Action::GetProperty
            | Action::GotoFrame2 { .. }
            | Action::Greater
            | Action::If(_)
            | Action::InstanceOf
            | Action::Less
            | Action::Less2
            | Action::Modulo
            | Action::Multiply
            | Action::Or
            | Action::Pop
            | Action::RemoveSprite
            | Action::Return
            | Action::SetTarget2
            | Action::StrictEquals
            | Action::StringAdd
            | Action::StringEquals
            | Action::StringGreater
            | Action::StringLess
            | Action::Subtract
            | Action::Throw
            | Action::Trace
            | Action::WaitForFrame2 { .. }
            | Action::With(_) => -1,
            Action::AsciiToChar
            | Action::CharToAscii
            | Action::ConstantPool(_)
            | Action::Decrement
            | Action::End
            | Action::EndDrag
            | Action::Enumerate
            | Action::Enumerate2
            | Action::GetUrl { .. }
            | Action::GetVariable
            | Action::GotoFrame(_)
            | Action::GotoLabel(_)
            | Action::Increment
            | Action::Jump(_)
            | Action::MBAsciiToChar
            | Action::MBCharToAscii
            | Action::MBStringLength
            | Action::NextFrame
            | Action::Not
            | Action::Play
            | Action::PrevFrame
            | Action::RandomNumber
            | Action::SetTarget(_)
            | Action::StackSwap
            | Action::Stop
            | Action::StoreRegister(_)
            | Action::StopSounds
            | Action::StringLength
            | Action::TargetPath
            | Action::ToInteger
            | Action::ToNumber
            | Action::ToString
            | Action::ToggleQuality
            | Action::Try { .. }
            | Action::TypeOf
            | Action::WaitForFrame { .. } => 0,
            Action::DefineFunction { name, .. } | Action::DefineFunction2 { name, .. } => {
                i32::from(name.is_empty())
            }
            Action::DefineLocal
            | Action::Delete
            | Action::Extends
            | Action::GetUrl2 { .. }
            | Action::MBStringExtract
            | Action::SetVariable
            | Action::StringExtract => -2,
            Action::CloneSprite | Action::SetMember | Action::SetProperty => -3,
            Action::GetTime | Action::NewObject | Action::PushDuplicate => 1,
            Action::Push(values) => values.len() as i32,

            Action::CallFunction => panic!("CallFunction must have explicit stack delta provided!"),
            Action::CallMethod => panic!("CallMethod must have explicit stack delta provided!"),
            Action::ImplementsOp => panic!("ImplementsOp must have explicit stack delta provided!"),
            Action::InitArray => panic!("InitArray must have explicit stack delta provided!"),
            Action::InitObject => panic!("InitObject must have explicit stack delta provided!"),
            Action::NewMethod => panic!("NewMethod must have explicit stack delta provided!"),
            Action::StartDrag => panic!("StartDrag must have explicit stack delta provided!"),
        }
    }
}
