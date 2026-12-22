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

use std::collections::HashMap;

use crate::graph::item_arena::ItemId;

use super::super::action::{Action, ActionBase, UTF8_CHARSET};
use super::super::action_graph_source::{SharedActionItems, SharedRegNames};
use super::super::model::function_action_item::FunctionActionItem;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::translate_stack::TranslateStack;
use crate::graph::unit_arena::must_source_rc;

/// Preload/suppress flag bits for
/// [`ActionDefineFunction2::new`] (the nine wire flags).
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct DefineFunction2Flags(u16);

impl DefineFunction2Flags {
    pub const PRELOAD_PARENT: Self = Self(1 << 0);
    pub const PRELOAD_ROOT: Self = Self(1 << 1);
    pub const SUPPRESS_SUPER: Self = Self(1 << 2);
    pub const PRELOAD_SUPER: Self = Self(1 << 3);
    pub const SUPPRESS_ARGUMENTS: Self = Self(1 << 4);
    pub const PRELOAD_ARGUMENTS: Self = Self(1 << 5);
    pub const SUPPRESS_THIS: Self = Self(1 << 6);
    pub const PRELOAD_THIS: Self = Self(1 << 7);
    pub const PRELOAD_GLOBAL: Self = Self(1 << 8);

    #[must_use]
    pub const fn bit(on: bool, flag: Self) -> Self {
        if on { flag } else { Self(0) }
    }

    #[must_use]
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

impl std::ops::BitOr for DefineFunction2Flags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// Define function 2 (Java `ActionDefineFunction2`).
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent flags, each accessed separately; packing into bits would only add accessors"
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
#[expect(
    clippy::cast_possible_truncation,
    reason = "(int) cast of the UB long (small bit widths)"
)]
pub(super) fn ub_i32(
    sis: &mut SwfInputStream<'_>,
    n_bits: i32,
) -> Result<i32, EndOfStreamException> {
    Ok(sis.read_ub(n_bits)? as i32)
}

impl ActionDefineFunction2 {
    /// Constructs the action (Java 15-argument
    /// constructor, in Java parameter order).
    #[must_use]
    pub fn new(
        function_name: &str,
        flags: DefineFunction2Flags,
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
            preload_parent_flag: flags.contains(DefineFunction2Flags::PRELOAD_PARENT),
            preload_root_flag: flags.contains(DefineFunction2Flags::PRELOAD_ROOT),
            suppress_super_flag: flags.contains(DefineFunction2Flags::SUPPRESS_SUPER),
            preload_super_flag: flags.contains(DefineFunction2Flags::PRELOAD_SUPER),
            suppress_arguments_flag: flags.contains(DefineFunction2Flags::SUPPRESS_ARGUMENTS),
            preload_arguments_flag: flags.contains(DefineFunction2Flags::PRELOAD_ARGUMENTS),
            suppress_this_flag: flags.contains(DefineFunction2Flags::SUPPRESS_THIS),
            preload_this_flag: flags.contains(DefineFunction2Flags::PRELOAD_THIS),
            reserved: 0,
            preload_global_flag: flags.contains(DefineFunction2Flags::PRELOAD_GLOBAL),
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

    /// Register names (Java `getRegNames`).
    #[must_use]
    pub fn get_reg_names(&self) -> HashMap<i32, String> {
        let mut ret: HashMap<i32, String> = HashMap::new();
        for (index, reg) in self.param_registers.iter().enumerate() {
            if *reg != 0
                && let Some(name) = self.param_names.get(index)
            {
                ret.insert(*reg, name.clone());
            }
        }
        let mut pos = 1;
        let preloads = [
            (self.preload_this_flag, "this"),
            (self.preload_arguments_flag, "arguments"),
            (self.preload_super_flag, "super"),
            (self.preload_root_flag, "_root"),
            (self.preload_parent_flag, "_parent"),
            (self.preload_global_flag, "_global"),
        ];
        for (flag, name) in preloads {
            if flag {
                ret.insert(pos, name.to_string());
                pos += 1;
            }
        }
        ret
    }

    /// First free register (Java `getFirstRegister`).
    #[must_use]
    pub const fn get_first_register(&self) -> i32 {
        let mut pos = 1;
        if self.preload_this_flag {
            pos += 1;
        }
        if self.preload_arguments_flag {
            pos += 1;
        }
        if self.preload_super_flag {
            pos += 1;
        }
        if self.preload_root_flag {
            pos += 1;
        }
        if self.preload_parent_flag {
            pos += 1;
        }
        if self.preload_global_flag {
            pos += 1;
        }
        pos
    }
}

impl Action for ActionDefineFunction2 {
    fn action_container_window(&self) -> Option<(i64, Vec<i64>)> {
        Some((
            i64::from(
                self.base
                    .bytes_length_for(Action::content_bytes_length(self)),
            ),
            self.get_container_sizes(),
        ))
    }

    fn action_base(&self) -> &ActionBase {
        &self.base
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn clone_action(&self) -> Box<dyn Action> {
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

    fn action_translate_container(
        &self,
        content: Vec<Vec<crate::ir::Stmt>>,
        line_start_item: Option<SourceId>,
        stack: &mut TranslateStack,
        _output: &mut Vec<ItemId>,
        _reg_names: &SharedRegNames,
        _variables: &SharedActionItems,
        functions: &SharedActionItems,
    ) {
        let func_list = FunctionActionItem::inner_functions_from(&functions.borrow());
        let body = content.into_iter().next().unwrap_or_default();
        let fti = FunctionActionItem::new(
            Some(self.clone_rc()),
            line_start_item,
            self.function_name.clone(),
            self.param_names.clone(),
            self.get_reg_names(),
            Vec::new(),
            self.constant_pool.clone().unwrap_or_default(),
            self.get_first_register(),
            Vec::new(),
            func_list,
            false,
            Vec::new(),
            Some(self.param_registers.clone()),
        );
        let line = line_start_item
            .as_ref()
            .map_or(0, |item| must_source_rc(*item).get_line());
        let expr = fti.as2_function_expr(body, line);
        functions.borrow_mut().insert(
            self.function_name.clone(),
            alloc_current(Box::new(fti.arena_copy())),
        );
        stack.push_ir(alloc_current(Box::new(fti)), expr);
    }

    fn java_to_string(&self) -> String {
        "DefineFunction2".to_string()
    }
}
