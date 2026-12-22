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

use crate::flash::action::model::function_action_item::FunctionActionItemArgs;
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

pub use super::define_function2_flags::DefineFunction2Flags;

/// Define function 2 (Java `ActionDefineFunction2`).
#[derive(Debug, Clone)]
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
    /// Preload/suppress flag bits (Java
    /// `preloadParentFlag` etc.).
    pub flags: DefineFunction2Flags,
    /// Reserved bits (Java `reserved`).
    pub reserved: i32,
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
            flags,
            reserved: 0,
            register_count,
            code_size,
            constant_pool: None,
        }
    }

    /// Preload-parent flag (Java `preloadParentFlag`).
    #[must_use]
    pub const fn preload_parent_flag(&self) -> bool {
        self.flags.contains(DefineFunction2Flags::PRELOAD_PARENT)
    }

    /// Preload-root flag (Java `preloadRootFlag`).
    #[must_use]
    pub const fn preload_root_flag(&self) -> bool {
        self.flags.contains(DefineFunction2Flags::PRELOAD_ROOT)
    }

    /// Suppress-super flag (Java `suppressSuperFlag`).
    #[must_use]
    pub const fn suppress_super_flag(&self) -> bool {
        self.flags.contains(DefineFunction2Flags::SUPPRESS_SUPER)
    }

    /// Preload-super flag (Java `preloadSuperFlag`).
    #[must_use]
    pub const fn preload_super_flag(&self) -> bool {
        self.flags.contains(DefineFunction2Flags::PRELOAD_SUPER)
    }

    /// Suppress-arguments flag (Java
    /// `suppressArgumentsFlag`).
    #[must_use]
    pub const fn suppress_arguments_flag(&self) -> bool {
        self.flags
            .contains(DefineFunction2Flags::SUPPRESS_ARGUMENTS)
    }

    /// Preload-arguments flag (Java
    /// `preloadArgumentsFlag`).
    #[must_use]
    pub const fn preload_arguments_flag(&self) -> bool {
        self.flags.contains(DefineFunction2Flags::PRELOAD_ARGUMENTS)
    }

    /// Suppress-this flag (Java `suppressThisFlag`).
    #[must_use]
    pub const fn suppress_this_flag(&self) -> bool {
        self.flags.contains(DefineFunction2Flags::SUPPRESS_THIS)
    }

    /// Preload-this flag (Java `preloadThisFlag`).
    #[must_use]
    pub const fn preload_this_flag(&self) -> bool {
        self.flags.contains(DefineFunction2Flags::PRELOAD_THIS)
    }

    /// Preload-global flag (Java `preloadGlobalFlag`).
    #[must_use]
    pub const fn preload_global_flag(&self) -> bool {
        self.flags.contains(DefineFunction2Flags::PRELOAD_GLOBAL)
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
        let flags =
            DefineFunction2Flags::bit(preload_parent_flag, DefineFunction2Flags::PRELOAD_PARENT)
                | DefineFunction2Flags::bit(preload_root_flag, DefineFunction2Flags::PRELOAD_ROOT)
                | DefineFunction2Flags::bit(
                    suppress_super_flag,
                    DefineFunction2Flags::SUPPRESS_SUPER,
                )
                | DefineFunction2Flags::bit(
                    preload_super_flag,
                    DefineFunction2Flags::PRELOAD_SUPER,
                )
                | DefineFunction2Flags::bit(
                    suppress_arguments_flag,
                    DefineFunction2Flags::SUPPRESS_ARGUMENTS,
                )
                | DefineFunction2Flags::bit(
                    preload_arguments_flag,
                    DefineFunction2Flags::PRELOAD_ARGUMENTS,
                )
                | DefineFunction2Flags::bit(
                    suppress_this_flag,
                    DefineFunction2Flags::SUPPRESS_THIS,
                )
                | DefineFunction2Flags::bit(preload_this_flag, DefineFunction2Flags::PRELOAD_THIS)
                | DefineFunction2Flags::bit(
                    preload_global_flag,
                    DefineFunction2Flags::PRELOAD_GLOBAL,
                );
        Ok(Self {
            base: ActionBase::new(0x8E, action_length, UTF8_CHARSET),
            function_name,
            replaced_function_name: None,
            param_names,
            replaced_param_names: None,
            param_registers,
            flags,
            reserved,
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
            (self.preload_this_flag(), "this"),
            (self.preload_arguments_flag(), "arguments"),
            (self.preload_super_flag(), "super"),
            (self.preload_root_flag(), "_root"),
            (self.preload_parent_flag(), "_parent"),
            (self.preload_global_flag(), "_global"),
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
        if self.preload_this_flag() {
            pos += 1;
        }
        if self.preload_arguments_flag() {
            pos += 1;
        }
        if self.preload_super_flag() {
            pos += 1;
        }
        if self.preload_root_flag() {
            pos += 1;
        }
        if self.preload_parent_flag() {
            pos += 1;
        }
        if self.preload_global_flag() {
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
        let fti = FunctionActionItem::new(FunctionActionItemArgs {
            instruction: Some(self.clone_rc()),
            line_start_ins: line_start_item,
            function_name: self.function_name.clone(),
            param_names: self.param_names.clone(),
            reg_names: self.get_reg_names(),
            actions: Vec::new(),
            constants: self.constant_pool.clone().unwrap_or_default(),
            reg_start: self.get_first_register(),
            variables: Vec::new(),
            inner_functions: func_list,
            has_eval: false,
            param_positions: Vec::new(),
            param_registers: Some(self.param_registers.clone()),
        });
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
