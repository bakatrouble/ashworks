// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `swf5` field/container actions:
//! `ActionConstantPool`, `ActionDefineFunction`,
//! `ActionWith` (split of the `swf5` package module;
//! `ActionReturn`/`ActionStoreRegister` live in
//! `register`;
//! mapping in the port map).
//!
//! Documented deviations: `execute`, ASM export and
//! FlasmLexer constructors deferred (see `action` doc).

//! `ActionStoreRegister` (in `register`) Java `StoreTypeAction`
//! marker (variable-name resolution over stack/pool)
//! lands with the translate slice. Constant-pool
//! reads stop at the declared action length (Java's
//! limited stream) and keep partial entries on
//! end-of-stream, as Java's catch does.

use std::any::Any;
use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::pop_item::PopItem;

use super::super::action::{Action, ActionBase, UTF8_CHARSET};
use super::super::action_graph_source::{SharedActionItems, SharedRegNames};
use super::super::model::clauses::with_action_item::WithActionItem;
use super::super::model::function_action_item::FunctionActionItem;

/// Constant pool declaration (Java
/// `ActionConstantPool`).
#[derive(Debug, Clone)]
pub struct ActionConstantPool {
    /// Shared action state.
    pub base: ActionBase,
    /// Pool strings (Java `constantPool`).
    pub constant_pool: Vec<String>,
}

impl ActionConstantPool {
    /// Constructs the action (Java `(constantPool,
    /// charset)` constructor).
    #[must_use]
    pub fn new(constant_pool: Vec<String>, charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x88, 0, charset),
            constant_pool,
        }
    }

    /// Reads the pool (Java `(actionLength, sis)`
    /// constructor, bounded by the action length;
    /// end-of-stream keeps the partial pool).
    #[must_use]
    pub fn from_stream(sis: &mut SwfInputStream<'_>, action_length: i32) -> Self {
        let end_pos = sis.get_pos() + i64::from(action_length);
        let mut constant_pool = Vec::new();
        if let Ok(count) = sis.read_ui16() {
            for _ in 0..count {
                if sis.get_pos() >= end_pos {
                    break;
                }
                match sis.read_string() {
                    Ok(value) => constant_pool.push(value),
                    Err(_) => break,
                }
            }
        }
        Self {
            base: ActionBase::new(0x88, action_length, UTF8_CHARSET),
            constant_pool,
        }
    }

    /// Content length (Java `calculateSize(list)`:
    /// 2 + sum(len + 1) under the UTF-8 stand-in).
    #[must_use]
    pub fn calculate_size(constant_pool: &[String]) -> i32 {
        let mut res: i32 = 2;
        for value in constant_pool {
            res += i32::try_from(value.len() + 1).unwrap_or(i32::MAX);
        }
        res
    }
}

impl Action for ActionConstantPool {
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
        Self::calculate_size(&self.constant_pool)
    }

    fn java_to_string(&self) -> String {
        let mut ret = "ConstantPool".to_string();
        for (i, value) in self.constant_pool.iter().enumerate() {
            if i > 0 {
                ret.push(',');
            }
            ret.push_str(" \"");
            ret.push_str(&escape_action_script_string(value));
            ret.push('"');
        }
        ret
    }
}

/// Define function (Java `ActionDefineFunction`, a
/// `GraphSourceItemContainer` whose body handling is
/// deferred; see `swf5` module doc).
#[derive(Debug, Clone)]
pub struct ActionDefineFunction {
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
    /// Body size in bytes (Java `codeSize`).
    pub code_size: i32,
    /// Constant pool snapshot (Java `constantPool`,
    /// default null).
    pub constant_pool: Option<Vec<String>>,
}

impl ActionDefineFunction {
    /// Constructs the action (Java `(functionName,
    /// paramNames, codeSize, charset)` constructor).
    #[must_use]
    pub fn new(
        function_name: &str,
        param_names: Vec<String>,
        code_size: i32,
        charset: &str,
    ) -> Self {
        Self {
            base: ActionBase::new(0x9B, 0, charset),
            function_name: function_name.to_string(),
            replaced_function_name: None,
            param_names,
            replaced_param_names: None,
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
        let mut param_names = Vec::new();
        for _ in 0..num_params {
            param_names.push(sis.read_string()?);
        }
        let code_size = sis.read_ui16()?;
        Ok(Self {
            base: ActionBase::new(0x9B, action_length, UTF8_CHARSET),
            function_name,
            replaced_function_name: None,
            param_names,
            replaced_param_names: None,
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

impl Action for ActionDefineFunction {
    fn action_container_window(&self) -> Option<(i64, Vec<i64>)> {
        // Java getHeaderSize() = getBytesLength().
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
        // Java: getBytesLength(name) + 5 + sum(param + 1)
        // (UTF-8 stand-in; 5 = NUL + numParams + codeSize).
        let mut res = i32::try_from(self.function_name.len() + 5).unwrap_or(i32::MAX);
        for param in &self.param_names {
            res += i32::try_from(param.len() + 1).unwrap_or(i32::MAX);
        }
        res
    }

    fn java_to_string(&self) -> String {
        "DefineFunction".to_string()
    }

    fn action_translate_container(
        &self,
        content: Vec<Vec<Box<dyn GraphTargetItem>>>,
        line_start_item: Option<Rc<dyn GraphSourceItem>>,
        stack: &mut crate::graph::translate_stack::TranslateStack,
        _output: &mut Vec<Box<dyn GraphTargetItem>>,
        _reg_names: &SharedRegNames,
        _variables: &SharedActionItems,
        functions: &SharedActionItems,
    ) {
        // Java translateContainer: function item pushed on
        // the stack and registered in the functions map.
        let func_list = FunctionActionItem::inner_functions_from(&functions.borrow());
        let body = content.into_iter().next().unwrap_or_default();
        let fti = FunctionActionItem::new(
            Some(self.clone_rc()),
            line_start_item,
            self.function_name.clone(),
            self.param_names.clone(),
            std::collections::HashMap::new(),
            body,
            self.constant_pool.clone().unwrap_or_default(),
            1,
            Vec::new(),
            func_list,
            false,
            Vec::new(),
            None,
        );
        functions
            .borrow_mut()
            .insert(self.function_name.clone(), Box::new(fti.clone()));
        stack.push(Box::new(fti));
    }
}

/// With (Java `ActionWith`, a
/// `GraphSourceItemContainer` whose body handling is
/// deferred; see `swf5` module doc).
#[derive(Debug, Clone)]
pub struct ActionWith {
    /// Shared action state.
    pub base: ActionBase,
    /// Body size in bytes (Java `codeSize`).
    pub code_size: i32,
    /// SWF version this was read under (Java
    /// `version`).
    pub version: i32,
}

impl ActionWith {
    /// Constructs the action (Java `(codeSize, charset)`
    /// constructor).
    #[must_use]
    pub fn new(code_size: i32, charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x94, 2, charset),
            code_size,
            version: 0,
        }
    }

    /// Reads the header (Java `(actionLength, sis,
    /// version)` constructor); the body is not consumed
    /// here.
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
        version: i32,
    ) -> Result<Self, EndOfStreamException> {
        let code_size = sis.read_ui16()?;
        Ok(Self {
            base: ActionBase::new(0x94, action_length, UTF8_CHARSET),
            code_size,
            version,
        })
    }

    /// Container sizes (Java `getContainerSizes`:
    /// the single body size).
    #[must_use]
    pub fn get_container_sizes(&self) -> Vec<i64> {
        vec![i64::from(self.code_size)]
    }
}

impl Action for ActionWith {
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
        2
    }

    fn action_translate_container(
        &self,
        content: Vec<Vec<Box<dyn GraphTargetItem>>>,
        line_start_item: Option<Rc<dyn GraphSourceItem>>,
        stack: &mut crate::graph::translate_stack::TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        _reg_names: &SharedRegNames,
        _variables: &SharedActionItems,
        _functions: &SharedActionItems,
    ) {
        // Java translateContainer: with-item over the
        // popped scope object goes to the output.
        let scope = stack
            .pop()
            .unwrap_or_else(|| Box::new(PopItem::fresh_for_stack()) as Box<dyn GraphTargetItem>);
        let body = content.into_iter().next().unwrap_or_default();
        stack.add_to_output(Box::new(WithActionItem::new(
            Some(self.clone_rc()),
            line_start_item,
            scope,
            body,
        )));
        let _ = output;
    }
}
