//! AVM1 action writers: goto/constant-pool/define-function.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/swf.rs (split)`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): moved verbatim except imports.

use super::encoder::{ActionEncoder, OpCode};
use crate::pcode::{Actions, FunctionParam};
use std::io::Result;
use swf::SwfStr;
use swf::write::SwfWriteExt;

impl<'a> ActionEncoder<'a> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "parameter count fits u16 in practice (upstream writer)"
    )]
    pub(super) fn write_define_function(
        &mut self,
        name: &str,
        params: &'a [String],
        actions: &'a Actions,
    ) -> Result<()> {
        // 1 zero byte for string name, 1 zero byte per param, 2 bytes for # of params,
        // 2 bytes for code length
        let len = params.iter().fold(name.len() + 1 + 2 + 2, |sum, p| {
            sum.saturating_add(p.len() + 1)
        });
        self.write_action_header(OpCode::DefineFunction, len)?;
        self.write_string(SwfStr::from_utf8_str(name))?;
        // The potential overflow is already caught by the action length
        self.write_u16(params.len() as u16)?;
        for param in params {
            self.write_string(SwfStr::from_utf8_str(param))?;
        }
        let length_offset = self.output.len();
        self.write_u16(0)?;
        let length_before_function = self.output.len();
        self.write_actions(actions)?;
        let length_after_function = self.output.len();
        self.write_block_length_at(length_offset, length_before_function, length_after_function)?;
        Ok(())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "upstream write_define_function_2 signature"
    )]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "parameter count fits u16 in practice (upstream writer)"
    )]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "AVM1 DefineFunction2 preload/suppress flag set (upstream)"
    )]
    pub(super) fn write_define_function_2(
        &mut self,
        name: &str,
        params: &'a [FunctionParam],
        actions: &'a Actions,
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
    ) -> Result<()> {
        let len = params.iter().fold(name.len() + 1 + 3 + 4, |sum, p| {
            sum.saturating_add(p.name.len() + 2)
        });
        self.write_action_header(OpCode::DefineFunction2, len)?;
        self.write_string(SwfStr::from_utf8_str(name))?;
        // The potential overflow is already caught by the action length
        self.write_u16(params.len() as u16)?;
        self.write_u8(register_count)?;
        let mut flags = 0;
        if preload_this {
            flags |= 1 << 0;
        }
        if suppress_this {
            flags |= 1 << 1;
        }
        if preload_arguments {
            flags |= 1 << 2;
        }
        if suppress_arguments {
            flags |= 1 << 3;
        }
        if preload_super {
            flags |= 1 << 4;
        }
        if suppress_super {
            flags |= 1 << 5;
        }
        if preload_root {
            flags |= 1 << 6;
        }
        if preload_parent {
            flags |= 1 << 7;
        }
        if preload_global {
            flags |= 1 << 8;
        }
        self.write_u16(flags)?;
        for param in params {
            self.write_u8(param.register)?;
            self.write_string(SwfStr::from_utf8_str(&param.name))?;
        }
        let length_offset = self.output.len();
        self.write_u16(0)?;
        let length_before_function = self.output.len();
        self.write_actions(actions)?;
        let length_after_function = self.output.len();
        self.write_block_length_at(length_offset, length_before_function, length_after_function)?;
        Ok(())
    }
}
