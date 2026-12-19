//! `Display` impls for pcode IR (text form used by upstream pcode tooling/tests).
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2_pcode/pcode.rs (split)`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): moved verbatim except imports.

use super::{Action, Actions, PushValue};
use crate::pcode::CatchTarget;
use indexmap::IndexMap;

impl std::fmt::Display for Actions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut labels_per_pos: IndexMap<usize, Vec<String>> = IndexMap::new();
        for (label, &pos) in &self.label_positions {
            labels_per_pos.entry(pos).or_default().push(label.clone());
        }
        for (i, action) in self.actions.iter().enumerate() {
            if let Some(labels) = labels_per_pos.get(&i) {
                for label in labels {
                    write!(f, "{label}:")?;
                }
            }
            writeln!(f, "{action}")?;
        }
        if let Some(labels) = labels_per_pos.get(&self.actions.len()) {
            for label in labels {
                write!(f, "{label}:")?;
            }
            writeln!(f)?;
        }
        Ok(())
    }
}

impl std::fmt::Display for Action {
    #[expect(
        clippy::too_many_lines,
        reason = "upstream exhaustive Action Display match"
    )]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Action::Add => write!(f, "Add"),
            Action::Add2 => write!(f, "Add2"),
            Action::And => write!(f, "And"),
            Action::AsciiToChar => write!(f, "AsciiToChar"),
            Action::BitAnd => write!(f, "BitAnd"),
            Action::BitLShift => write!(f, "BitLShift"),
            Action::BitOr => write!(f, "BitOr"),
            Action::BitRShift => write!(f, "BitRShift"),
            Action::BitURShift => write!(f, "BitURShift"),
            Action::BitXor => write!(f, "BitXor"),
            Action::Call => write!(f, "Call"),
            Action::CallFunction => write!(f, "CallFunction"),
            Action::CallMethod => write!(f, "CallMethod"),
            Action::CastOp => write!(f, "CastOp"),
            Action::CharToAscii => write!(f, "CharToAscii"),
            Action::CloneSprite => write!(f, "CloneSprite"),
            Action::ConstantPool(values) => {
                write!(f, "ConstantPool ")?;
                for (i, value) in values.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "\"{value}\"")?;
                }
                Ok(())
            }
            Action::Decrement => write!(f, "Decrement"),
            Action::DefineFunction {
                name,
                params,
                actions,
            } => {
                write!(f, "DefineFunction \"{}\", {}", name, params.len())?;
                for param in params {
                    write!(f, ", \"{param}\"")?;
                }
                writeln!(f, " {{")?;
                write!(f, "{actions}")?;
                write!(f, "}}")
            }
            Action::DefineFunction2 {
                name,
                params,
                actions,
                register_count,
                preload_this,
                suppress_this,
                preload_arguments,
                suppress_arguments,
                preload_super,
                suppress_super,
                preload_root,
                preload_parent,
                preload_global,
            } => {
                let num_params = params.len();
                write!(
                    f,
                    "DefineFunction2 \"{name}\", {num_params}, {register_count}, {preload_parent}, {preload_root}, {suppress_super}, {preload_super}, {suppress_arguments}, {preload_arguments}, {suppress_this}, {preload_this}, {preload_global}",
                )?;
                for param in params {
                    write!(f, ", {}, \"{}\"", param.register, param.name)?;
                }
                writeln!(f, " {{")?;
                write!(f, "{actions}")?;
                write!(f, "}}")
            }
            Action::DefineLocal => write!(f, "DefineLocal"),
            Action::DefineLocal2 => write!(f, "DefineLocal2"),
            Action::Delete => write!(f, "Delete"),
            Action::Delete2 => write!(f, "Delete2"),
            Action::Divide => write!(f, "Divide"),
            Action::End => write!(f, "End"),
            Action::EndDrag => write!(f, "EndDrag"),
            Action::Enumerate => write!(f, "Enumerate"),
            Action::Enumerate2 => write!(f, "Enumerate2"),
            Action::Equals => write!(f, "Equals"),
            Action::Equals2 => write!(f, "Equals2"),
            Action::Extends => write!(f, "Extends"),
            Action::GetMember => write!(f, "GetMember"),
            Action::GetProperty => write!(f, "GetProperty"),
            Action::GetTime => write!(f, "GetTime"),
            Action::GetUrl { url, target } => write!(f, "GetUrl \"{url}\", \"{target}\""),
            Action::GetUrl2 {
                load_variables,
                load_target,
                method,
            } => write!(f, "GetUrl2 {load_variables}, {load_target}, {method}"),
            Action::GetVariable => write!(f, "GetVariable"),
            Action::GotoFrame(frame) => write!(f, "GotoFrame {frame}"),
            Action::GotoFrame2 { scene_bias, play } => {
                if *scene_bias > 0 {
                    write!(f, "GotoFrame2 true, {play}, {scene_bias}")
                } else {
                    write!(f, "GotoFrame2 false, {play}")
                }
            }
            Action::GotoLabel(label) => write!(f, "GotoLabel \"{label}\""),
            Action::Greater => write!(f, "Greater"),
            Action::If(label) => write!(f, "If {label}"),
            Action::ImplementsOp => write!(f, "ImplementsOp"),
            Action::Increment => write!(f, "Increment"),
            Action::InitArray => write!(f, "InitArray"),
            Action::InitObject => write!(f, "InitObject"),
            Action::InstanceOf => write!(f, "InstanceOf"),
            Action::Jump(label) => write!(f, "Jump {label}"),
            Action::Less => write!(f, "Less"),
            Action::Less2 => write!(f, "Less2"),
            Action::MBAsciiToChar => write!(f, "MBAsciiToChar"),
            Action::MBCharToAscii => write!(f, "MBCharToAscii"),
            Action::MBStringExtract => write!(f, "MBStringExtract"),
            Action::MBStringLength => write!(f, "MBStringLength"),
            Action::Modulo => write!(f, "Modulo"),
            Action::Multiply => write!(f, "Multiply"),
            Action::NewMethod => write!(f, "NewMethod"),
            Action::NewObject => write!(f, "NewObject"),
            Action::NextFrame => write!(f, "NextFrame"),
            Action::Not => write!(f, "Not"),
            Action::Or => write!(f, "Or"),
            Action::Play => write!(f, "Play"),
            Action::Pop => write!(f, "Pop"),
            Action::PrevFrame => write!(f, "PrevFrame"),
            Action::Push(values) => {
                write!(f, "Push ")?;
                for (i, value) in values.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    match value {
                        PushValue::Float(v) if v.is_nan() => write!(f, "NaN")?,
                        PushValue::Float(v) if v.is_infinite() => write!(f, "Infinity")?,
                        _ => write!(f, "{value}")?,
                    }
                }
                Ok(())
            }
            Action::PushDuplicate => write!(f, "PushDuplicate"),
            Action::RandomNumber => write!(f, "RandomNumber"),
            Action::RemoveSprite => write!(f, "RemoveSprite"),
            Action::Return => write!(f, "Return"),
            Action::SetMember => write!(f, "SetMember"),
            Action::SetProperty => write!(f, "SetProperty"),
            Action::SetTarget(target) => write!(f, "SetTarget \"{target}\""),
            Action::SetTarget2 => write!(f, "SetTarget2"),
            Action::SetVariable => write!(f, "SetVariable"),
            Action::StackSwap => write!(f, "StackSwap"),
            Action::StartDrag => write!(f, "StartDrag"),
            Action::Stop => write!(f, "Stop"),
            Action::StopSounds => write!(f, "StopSounds"),
            Action::StoreRegister(r) => write!(f, "StoreRegister {r}"),
            Action::StrictEquals => write!(f, "StrictEquals"),
            Action::StringAdd => write!(f, "StringAdd"),
            Action::StringEquals => write!(f, "StringEquals"),
            Action::StringExtract => write!(f, "StringExtract"),
            Action::StringGreater => write!(f, "StringGreater"),
            Action::StringLength => write!(f, "StringLength"),
            Action::StringLess => write!(f, "StringLess"),
            Action::Subtract => write!(f, "Subtract"),
            Action::TargetPath => write!(f, "TargetPath"),
            Action::Throw => write!(f, "Throw"),
            Action::ToInteger => write!(f, "ToInteger"),
            Action::ToNumber => write!(f, "ToNumber"),
            Action::ToString => write!(f, "ToString"),
            Action::ToggleQuality => write!(f, "ToggleQuality"),
            Action::Try {
                try_body,
                catch_body,
                finally_body,
            } => {
                if let Some((catch_target, catch_actions)) = catch_body {
                    match catch_target {
                        CatchTarget::Variable(v) => writeln!(f, "Try \"{v}\" {{")?,
                        CatchTarget::Register(r) => writeln!(f, "Try register\"{r}\" {{")?,
                    }
                    write!(f, "{try_body}")?;
                    writeln!(f, "}}")?;
                    writeln!(f, "Catch {{")?;
                    write!(f, "{catch_actions}")?;
                } else {
                    writeln!(f, "Try {{")?;
                    write!(f, "{try_body}")?;
                }
                if let Some(finally_actions) = finally_body {
                    writeln!(f, "}}")?;
                    writeln!(f, "Finally {{")?;
                    write!(f, "{finally_actions}")?;
                }
                write!(f, "}}")?;
                Ok(())
            }
            Action::Trace => write!(f, "Trace"),
            Action::TypeOf => write!(f, "TypeOf"),
            Action::WaitForFrame { frame, skip_count } => {
                write!(f, "WaitForFrame {frame}, {skip_count}")
            }
            Action::WaitForFrame2 { skip_count } => {
                write!(f, "WaitForFrame2 {skip_count}")
            }
            Action::With(actions) => {
                writeln!(f, "With {{")?;
                write!(f, "{actions}")?;
                write!(f, "}}")
            }
        }
    }
}

impl std::fmt::Display for PushValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PushValue::Null => write!(f, "null"),
            PushValue::Undefined => write!(f, "undefined"),
            PushValue::String(s) => write!(f, "\"{s}\""),
            PushValue::Integer(i) => write!(f, "{i}"),
            PushValue::Float(v) => {
                let mut s = v.to_string();
                // Ensure at least one decimal place, for FFDEC compatibility
                if !s.contains('.') {
                    s.push_str(".0");
                }
                write!(f, "{s}")
            }
            PushValue::True => write!(f, "true"),
            PushValue::False => write!(f, "false"),
            PushValue::Register(r) => write!(f, "register{r}"),
            PushValue::Constant(c) => write!(f, "constant{c}"),
        }
    }
}
