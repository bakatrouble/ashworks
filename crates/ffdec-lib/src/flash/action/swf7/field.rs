// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `swf7/ActionDefineFunction2.java` and
//! `swf7/ActionTry.java` (split of the `swf7` package
//! module; mapping in the port map).
//!
//! Documented deviations: `execute`, `translate`
//! (model items), ASM export, reg-name/container
//! translation and FlasmLexer constructors are
//! deferred to later slices (see `action` module
//! doc). Both are Java `GraphSourceItemContainer`s;
//! the minimal reader skips their bodies (see
//! `reader` module doc). `ActionTry.from_stream`
//! requires `actionLength >= 7` (Java throws
//! `InvalidActionException` below that, which
//! `readAction` converts to a zero-filled
//! `ActionUnknown`; the reader checks the length
//! before dispatching here).

use std::any::Any;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;

use super::super::action::{Action, ActionBase, UTF8_CHARSET};

/// Define function 2 (Java `ActionDefineFunction2`).
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Java carries the nine preload/suppress flag fields verbatim"
)]
pub struct ActionDefineFunction2 {
    /// Shared action state.
    pub base: ActionBase,
    /// Function name (Java `functionName`).
    pub function_name: String,
    /// Replaced name once deobfuscated (Java
    /// `replacedFunctionName`, default null).
    pub replaced_function_name: Option<String>,
    /// Parameter names (Java `paramNames`).
    pub param_names: Vec<String>,
    /// Replaced parameter names (Java
    /// `replacedParamNames`, default null).
    pub replaced_param_names: Option<Vec<String>>,
    /// Parameter registers (Java `paramRegisters`).
    pub param_registers: Vec<i32>,
    /// Preload flags (Java `preloadParentFlag` etc.).
    pub preload_parent_flag: bool,
    /// Preload flags (Java `preloadRootFlag`).
    pub preload_root_flag: bool,
    /// Suppress flag (Java `suppressSuperFlag`).
    pub suppress_super_flag: bool,
    /// Preload flag (Java `preloadSuperFlag`).
    pub preload_super_flag: bool,
    /// Suppress flag (Java `suppressArgumentsFlag`).
    pub suppress_arguments_flag: bool,
    /// Preload flag (Java `preloadArgumentsFlag`).
    pub preload_arguments_flag: bool,
    /// Suppress flag (Java `suppressThisFlag`).
    pub suppress_this_flag: bool,
    /// Preload flag (Java `preloadThisFlag`).
    pub preload_this_flag: bool,
    /// Reserved bits (Java `reserved`).
    pub reserved: i32,
    /// Preload flag (Java `preloadGlobalFlag`).
    pub preload_global_flag: bool,
    /// Register count (Java `registerCount`).
    pub register_count: i32,
    /// Body size in bytes (Java `codeSize`).
    pub code_size: i32,
    /// Constant pool snapshot (Java `constantPool`,
    /// default null).
    pub constant_pool: Option<Vec<String>>,
}

/// Reads one UB field as `i32` (Java `(int) readUB`
/// casts); the cast lints are noted at each site via
/// the helper's allow.
#[allow(
    clippy::cast_possible_truncation,
    reason = "Java (int) cast of the UB long (small bit widths)"
)]
fn ub_i32(sis: &mut SwfInputStream<'_>, n_bits: i32) -> Result<i32, EndOfStreamException> {
    Ok(sis.read_ub(n_bits)? as i32)
}

impl ActionDefineFunction2 {
    /// Constructs the action (Java 15-argument
    /// constructor, in Java parameter order).
    #[must_use]
    #[allow(
        clippy::too_many_arguments,
        clippy::fn_params_excessive_bools,
        reason = "Java constructor arity mirrors the upstream signature (9 flag booleans)"
    )]
    pub fn new(
        function_name: &str,
        preload_parent_flag: bool,
        preload_root_flag: bool,
        suppress_super_flag: bool,
        preload_super_flag: bool,
        suppress_arguments_flag: bool,
        preload_arguments_flag: bool,
        suppress_this_flag: bool,
        preload_this_flag: bool,
        preload_global_flag: bool,
        register_count: i32,
        code_size: i32,
        param_names: Vec<String>,
        param_registers: Vec<i32>,
        charset: &str,
    ) -> Self {
        Self {
            base: ActionBase::new(0x8E, 0, charset),
            function_name: function_name.to_string(),
            replaced_function_name: None,
            param_names,
            replaced_param_names: None,
            param_registers,
            preload_parent_flag,
            preload_root_flag,
            suppress_super_flag,
            preload_super_flag,
            suppress_arguments_flag,
            preload_arguments_flag,
            suppress_this_flag,
            preload_this_flag,
            reserved: 0,
            preload_global_flag,
            register_count,
            code_size,
            constant_pool: None,
        }
    }

    /// Reads the header (Java `(actionLength, sis)`
    /// constructor); the body is not consumed here.
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
    ) -> Result<Self, EndOfStreamException> {
        let function_name = sis.read_string()?;
        let num_params = sis.read_ui16()?;
        let register_count = sis.read_ui8()?;
        let preload_parent_flag = sis.read_ub(1)? == 1;
        let preload_root_flag = sis.read_ub(1)? == 1;
        let suppress_super_flag = sis.read_ub(1)? == 1;
        let preload_super_flag = sis.read_ub(1)? == 1;
        let suppress_arguments_flag = sis.read_ub(1)? == 1;
        let preload_arguments_flag = sis.read_ub(1)? == 1;
        let suppress_this_flag = sis.read_ub(1)? == 1;
        let preload_this_flag = sis.read_ub(1)? == 1;
        let reserved = ub_i32(sis, 7)?;
        let preload_global_flag = sis.read_ub(1)? == 1;
        let mut param_registers = Vec::new();
        let mut param_names = Vec::new();
        for _ in 0..num_params {
            param_registers.push(sis.read_ui8()?);
            param_names.push(sis.read_string()?);
        }
        let code_size = sis.read_ui16()?;
        Ok(Self {
            base: ActionBase::new(0x8E, action_length, UTF8_CHARSET),
            function_name,
            replaced_function_name: None,
            param_names,
            replaced_param_names: None,
            param_registers,
            preload_parent_flag,
            preload_root_flag,
            suppress_super_flag,
            preload_super_flag,
            suppress_arguments_flag,
            preload_arguments_flag,
            suppress_this_flag,
            preload_this_flag,
            reserved,
            preload_global_flag,
            register_count,
            code_size,
            constant_pool: None,
        })
    }

    /// Container sizes (Java `getContainerSizes`:
    /// the single body size).
    #[must_use]
    pub fn get_container_sizes(&self) -> Vec<i64> {
        vec![i64::from(self.code_size)]
    }
}

impl Action for ActionDefineFunction2 {
    fn action_base(&self) -> &ActionBase {
        &self.base
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn clone_box(&self) -> Box<dyn Action> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn content_bytes_length(&self) -> i32 {
        // Java: getBytesLength(name) + 8 + sum(param + 2)
        // (UTF-8 stand-in; 8 = NUL + numParams +
        // registerCount + flags + codeSize).
        let mut res = i32::try_from(self.function_name.len() + 8).unwrap_or(i32::MAX);
        for param in &self.param_names {
            res += i32::try_from(param.len() + 2).unwrap_or(i32::MAX);
        }
        res
    }

    fn java_to_string(&self) -> String {
        "DefineFunction2".to_string()
    }
}

/// Try/catch/finally (Java `ActionTry`).
#[derive(Debug, Clone)]
pub struct ActionTry {
    /// Shared action state.
    pub base: ActionBase,
    /// Reserved bits (Java `reserved`).
    pub reserved: i32,
    /// Catch target is a register (Java
    /// `catchInRegisterFlag`).
    pub catch_in_register_flag: bool,
    /// Finally block present (Java `finallyBlockFlag`).
    pub finally_block_flag: bool,
    /// Catch block present (Java `catchBlockFlag`).
    pub catch_block_flag: bool,
    /// Catch variable name (Java `catchName`, when not
    /// in a register).
    pub catch_name: Option<String>,
    /// Catch register (Java `catchRegister`, when in a
    /// register).
    pub catch_register: i32,
    /// Try body size (Java `trySize`).
    pub try_size: i64,
    /// Catch body size (Java `catchSize`).
    pub catch_size: i64,
    /// Finally body size (Java `finallySize`).
    pub finally_size: i64,
    /// SWF version this was read under (Java
    /// `version`).
    pub version: i32,
}

impl ActionTry {
    /// Constructs the action (Java 10-argument
    /// constructor, in Java parameter order).
    #[must_use]
    #[allow(
        clippy::too_many_arguments,
        reason = "Java constructor arity mirrors the upstream signature"
    )]
    pub fn new(
        catch_in_register_flag: bool,
        finally_block_flag: bool,
        catch_block_flag: bool,
        catch_name: Option<String>,
        catch_register: i32,
        try_size: i64,
        catch_size: i64,
        finally_size: i64,
        version: i32,
        charset: &str,
    ) -> Self {
        Self {
            base: ActionBase::new(0x8F, 0, charset),
            reserved: 0,
            catch_in_register_flag,
            finally_block_flag,
            catch_block_flag,
            catch_name,
            catch_register,
            try_size,
            catch_size,
            finally_size,
            version,
        }
    }

    /// Reads the header (Java `(actionLength, sis,
    /// version)` constructor); requires
    /// `action_length >= 7` (see module doc). Bodies
    /// are not consumed here.
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
        version: i32,
    ) -> Result<Self, EndOfStreamException> {
        let reserved = ub_i32(sis, 5)?;
        let catch_in_register_flag = sis.read_ub(1)? == 1;
        let finally_block_flag = sis.read_ub(1)? == 1;
        let catch_block_flag = sis.read_ub(1)? == 1;
        let try_size = i64::from(sis.read_ui16()?);
        let catch_size = i64::from(sis.read_ui16()?);
        let finally_size = i64::from(sis.read_ui16()?);
        let (catch_name, catch_register) = if catch_in_register_flag {
            (None, sis.read_ui8()?)
        } else {
            (Some(sis.read_string()?), 0)
        };
        Ok(Self {
            base: ActionBase::new(0x8F, action_length, UTF8_CHARSET),
            reserved,
            catch_in_register_flag,
            finally_block_flag,
            catch_block_flag,
            catch_name,
            catch_register,
            try_size,
            catch_size,
            finally_size,
            version,
        })
    }

    /// Container sizes (Java `getContainerSizes`:
    /// try size, then catch/finally sizes when their
    /// flags are set).
    #[must_use]
    pub fn get_container_sizes(&self) -> Vec<i64> {
        let mut ret = vec![self.try_size];
        if self.catch_block_flag {
            ret.push(self.catch_size);
        }
        if self.finally_block_flag {
            ret.push(self.finally_size);
        }
        ret
    }

    /// Total declared body bytes (sum of all three
    /// sizes; the minimal reader's skip amount).
    #[must_use]
    pub fn total_body_size(&self) -> i64 {
        self.try_size + self.catch_size + self.finally_size
    }
}

impl Action for ActionTry {
    fn action_base(&self) -> &ActionBase {
        &self.base
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn clone_box(&self) -> Box<dyn Action> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn content_bytes_length(&self) -> i32 {
        // Java: 8 (+ name length, no NUL, when the
        // catch target is a name; the +1 in the base 8
        // accounts for the register byte or the NUL).
        let mut res: i32 = 8;
        if !self.catch_in_register_flag {
            let name_len = self.catch_name.as_ref().map_or(0, String::len);
            res += i32::try_from(name_len).unwrap_or(i32::MAX);
        }
        res
    }
}
