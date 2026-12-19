//! AVM1 action writers: with/try/control/push/url/wait.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/swf.rs (split)`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): moved verbatim except imports.

use super::encoder::PendingLabelWrite;
use super::encoder::{ActionEncoder, OpCode};
use crate::pcode::{Actions, CatchTarget, PushValue};
use std::io::Result;
use swf::SwfStr;
use swf::write::SwfWriteExt;

impl<'a> ActionEncoder<'a> {
    pub(super) fn write_with(&mut self, actions: &'a Actions) -> Result<()> {
        self.write_action_header(OpCode::With, 2)?;
        let length_offset = self.output.len();
        self.write_u16(0)?;
        let length_before = self.output.len();
        self.write_actions(actions)?;
        let length_after = self.output.len();
        self.write_block_length_at(length_offset, length_before, length_after)?;
        Ok(())
    }

    pub(super) fn write_try(
        &mut self,
        try_body: &'a Actions,
        catch_body: Option<&'a (CatchTarget, Actions)>,
        finally_body: Option<&'a Actions>,
    ) -> Result<()> {
        let len = 7 + if let Some((CatchTarget::Variable(name), _)) = catch_body {
            name.len() + 1
        } else {
            1
        };
        self.write_action_header(OpCode::Try, len)?;

        let mut flags = 0;
        if catch_body.is_some() {
            flags |= 1 << 0;
        }
        if finally_body.is_some() {
            flags |= 1 << 1;
        }
        if matches!(catch_body, Some((CatchTarget::Register(_), _))) {
            flags |= 1 << 2;
        }
        self.write_u8(flags)?;

        let try_offset = self.output.len();
        self.write_u16(0)?; // This will get replaced later.
        let catch_offset = self.output.len();
        self.write_u16(0)?; // This will get replaced later.
        let finally_offset = self.output.len();
        self.write_u16(0)?; // This will get replaced later.

        match catch_body {
            Some((CatchTarget::Variable(name), _)) => {
                self.write_string(SwfStr::from_utf8_str(name))?;
            }
            Some((CatchTarget::Register(i), _)) => self.write_u8(*i)?,
            None => self.write_u8(0)?,
        }

        let len_before_try = self.output.len();
        self.write_actions(try_body)?;

        let len_before_catch = self.output.len();
        if let Some((_, catch_body)) = catch_body {
            self.write_actions(catch_body)?;
        }

        let len_before_finally = self.output.len();
        if let Some(finally_body) = finally_body {
            self.write_actions(finally_body)?;
        }
        let len_at_end = self.output.len();

        // Patch the sizes we allocated earlier
        self.write_block_length_at(try_offset, len_before_try, len_before_catch)?;
        self.write_block_length_at(catch_offset, len_before_catch, len_before_finally)?;
        self.write_block_length_at(finally_offset, len_before_finally, len_at_end)?;

        Ok(())
    }

    pub(super) fn write_if(&mut self, label: &'a str) -> Result<()> {
        self.write_action_header(OpCode::If, 2)?;
        self.pending_label_writes.push(PendingLabelWrite {
            label,
            offset_pos: self.output.len(),
        });
        self.write_i16(0)?;
        Ok(())
    }

    pub(super) fn write_jump(&mut self, label: &'a str) -> Result<()> {
        self.write_action_header(OpCode::Jump, 2)?;
        self.pending_label_writes.push(PendingLabelWrite {
            label,
            offset_pos: self.output.len(),
        });
        self.write_i16(0)?;
        Ok(())
    }

    pub(super) fn write_push(&mut self, values: &'a [PushValue]) -> Result<()> {
        let len = values
            .iter()
            .map(|v| match v {
                PushValue::String(string) => string.len() + 2,
                PushValue::Null | PushValue::Undefined => 1,
                PushValue::Register(_) | PushValue::False | PushValue::True => 2,
                PushValue::Float(_) => 9,
                PushValue::Integer(_) => 5,
                PushValue::Constant(v) => {
                    if *v < 256 {
                        2
                    } else {
                        3
                    }
                }
            })
            .sum();
        self.write_action_header(OpCode::Push, len)?;
        for value in values {
            self.write_push_value(value)?;
        }
        Ok(())
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "register numbers are u8 by construction (upstream)"
    )]
    pub(super) fn write_push_value(&mut self, value: &PushValue) -> Result<()> {
        match value {
            PushValue::String(string) => {
                self.write_u8(0)?;
                self.write_string(SwfStr::from_utf8_str(string))?;
            }
            PushValue::Float(v) => {
                self.write_u8(6)?;
                self.write_f64_me(*v)?;
            }
            PushValue::Null => {
                self.write_u8(2)?;
            }
            PushValue::Undefined => {
                self.write_u8(3)?;
            }
            PushValue::Register(v) => {
                self.write_u8(4)?;
                self.write_u8(*v)?;
            }
            PushValue::True => {
                self.write_u8(5)?;
                self.write_u8(1)?;
            }
            PushValue::False => {
                self.write_u8(5)?;
                self.write_u8(0)?;
            }
            PushValue::Integer(v) => {
                self.write_u8(7)?;
                self.write_i32(*v)?;
            }
            PushValue::Constant(v) => {
                if *v < 256 {
                    self.write_u8(8)?;
                    self.write_u8(*v as u8)?;
                } else {
                    self.write_u8(9)?;
                    self.write_u16(*v)?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn write_set_target(&mut self, target: &str) -> Result<()> {
        self.write_action_header(OpCode::SetTarget, target.len() + 1)?;
        self.write_string(SwfStr::from_utf8_str(target))?;
        Ok(())
    }

    pub(super) fn write_store_register(&mut self, register: u8) -> Result<()> {
        self.write_action_header(OpCode::StoreRegister, 1)?;
        self.write_u8(register)?;
        Ok(())
    }

    pub(super) fn write_get_url(&mut self, url: &str, target: &str) -> Result<()> {
        self.write_action_header(OpCode::GetUrl, url.len() + target.len() + 2)?;
        self.write_string(SwfStr::from_utf8_str(url))?;
        self.write_string(SwfStr::from_utf8_str(target))?;
        Ok(())
    }

    pub(super) fn write_get_url_2(
        &mut self,
        load_variables: bool,
        load_target: bool,
        method: u8,
    ) -> Result<()> {
        self.write_action_header(OpCode::GetUrl2, 1)?;
        let mut flags = 0;
        flags |= method & 0x3;
        flags |= u8::from(load_target) << 6;
        flags |= u8::from(load_variables) << 7;
        self.write_u8(flags)?;
        Ok(())
    }

    pub(super) fn write_wait_for_frame(
        &mut self,
        frame: u16,
        num_actions_to_skip: u8,
    ) -> Result<()> {
        self.write_action_header(OpCode::WaitForFrame, 3)?;
        self.write_u16(frame)?;
        self.write_u8(num_actions_to_skip)?;
        Ok(())
    }

    pub(super) fn write_wait_for_frame_2(&mut self, num_actions_to_skip: u8) -> Result<()> {
        self.write_action_header(OpCode::WaitForFrame2, 1)?;
        self.write_u8(num_actions_to_skip)?;
        Ok(())
    }
}
