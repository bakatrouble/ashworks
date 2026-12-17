// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/ActionScriptFunction.java`:
//! a function value in the execute runtime
//! model (extends `ActionScriptObject` —
//! embedded as the first field `object`).

use std::collections::HashMap;

use super::action_script_object::ActionScriptObject;

/// An ActionScript function value (Java
/// `ActionScriptFunction`).
#[derive(Debug, Clone)]
pub struct ActionScriptFunction {
    /// Base object state (Java superclass fields).
    pub object: ActionScriptObject,
    /// Function offset (Java `functionOffset`).
    pub function_offset: i64,
    /// Function length (Java `functionLength`).
    pub function_length: i64,
    /// Function name (Java `functionName`).
    pub function_name: String,
    /// Parameter names (Java `paramNames`).
    pub param_names: Vec<String>,
    /// Register names by register index (Java
    /// `funcRegNames`).
    pub func_reg_names: HashMap<i32, String>,
}

impl ActionScriptFunction {
    /// Constructs a function value (Java
    /// constructor).
    #[must_use]
    pub fn new(
        function_offset: i64,
        function_length: i64,
        function_name: &str,
        param_names: Vec<String>,
        func_reg_names: HashMap<i32, String>,
    ) -> Self {
        Self {
            object: ActionScriptObject::new(),
            function_offset,
            function_length,
            function_name: function_name.to_string(),
            param_names,
            func_reg_names,
        }
    }

    /// Function name (Java `getFunctionName`).
    #[must_use]
    pub fn get_function_name(&self) -> &str {
        &self.function_name
    }

    /// Register names (Java `getFuncRegNames`).
    #[must_use]
    pub fn get_func_reg_names(&self) -> &HashMap<i32, String> {
        &self.func_reg_names
    }

    /// Function length (Java `getFunctionLength`).
    #[must_use]
    pub fn get_function_length(&self) -> i64 {
        self.function_length
    }

    /// Function offset (Java `getFunctionOffset`).
    #[must_use]
    pub fn get_function_offset(&self) -> i64 {
        self.function_offset
    }
}
