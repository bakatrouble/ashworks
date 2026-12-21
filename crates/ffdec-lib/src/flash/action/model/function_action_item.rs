// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `FunctionActionItem`: fields, `visit`,
//! printing, `getNeededSources`, result/newline hooks.
//! `toSource` is deferred with `ActionSourceGenerator`.
//! Deviations: boxed `variables`; null param names map to
//! empty (Java fallback); highlight/function hooks
//! dropped; scope swap runs on a cloned `LocalData`.

use std::any::Any;
use std::collections::HashMap;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::action::swf4::push::RegisterNumber;
use crate::graph::graph::Graph;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{
    ActionItem, ActionItemBase, is_valid_name, print_identifier, to_string_no_quotes_text,
};
use super::exit_items::ReturnActionItem;

/// Whether getter/setter forms are decompiled (Java
/// `DECOMPILE_GET_SET`).
pub const DECOMPILE_GET_SET: bool = true;
/// Register of `this` parameter.
pub const REGISTER_THIS: i32 = 1;
/// Register of `arguments` parameter.
pub const REGISTER_ARGUMENTS: i32 = 2;
/// Register of `super` parameter.
pub const REGISTER_SUPER: i32 = 3;
/// Register of `_root` parameter (Java
/// `REGISTER_ROOT`).
pub const REGISTER_ROOT: i32 = 4;
/// Register of `_parent` parameter (Java
/// `REGISTER_PARENT`).
pub const REGISTER_PARENT: i32 = 5;
/// Register of `_global` parameter (Java
/// `REGISTER_GLOBAL`).
pub const REGISTER_GLOBAL: i32 = 6;

/// Function value (Java `FunctionActionItem`).
#[derive(Debug)]
pub struct FunctionActionItem {
    action_item: ActionItemBase,
    /// Getter form (Java `isGetter`).
    pub is_getter: bool,
    /// Setter form (Java `isSetter`).
    pub is_setter: bool,
    /// Body actions (Java `actions`).
    pub actions: Vec<Box<dyn GraphTargetItem>>,
    /// Constant pool strings (Java `constants`).
    /// `Rc`-shared like the direct-value pool: immutable
    /// after construction, shared on clone.
    pub constants: std::rc::Rc<[String]>,
    /// Function name (Java `functionName`).
    pub function_name: String,
    /// Parameter names; empty = register fallback
    /// (Java `paramNames`, nulls mapped to empty).
    pub param_names: Vec<String>,
    /// Register names by register (Java `regNames`).
    pub reg_names: HashMap<i32, String>,
    /// Resolved function-name item (Java
    /// `calculatedFunctionName`).
    pub calculated_function_name: Option<Box<dyn GraphTargetItem>>,
    /// Body uses `eval` (Java `hasEval`).
    pub has_eval: bool,
    /// First parameter register (Java `regStart`).
    pub reg_start: i32,
    variables: Vec<Box<dyn GraphTargetItem>>,
    /// Inner functions (Java `innerFunctions`). `Rc`-shared
    /// on clone like Java's list reference: the entries
    /// mirror nested functions already present in `actions`,
    /// so deep-cloning them here doubles the clone size per
    /// nesting level (measured: 3.8M-clone / 59 GB burst on
    /// one corpus body, gdb-sampled in
    /// `FunctionActionItem::clone`).
    inner_functions: std::rc::Rc<Vec<FunctionActionItem>>,
    /// Parameter positions (Java `paramPositions`).
    pub param_positions: Vec<i32>,
    /// Parameter registers (Java `paramRegisters`).
    pub param_registers: Option<Vec<i32>>,
}

impl Clone for FunctionActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            is_getter: self.is_getter,
            is_setter: self.is_setter,
            actions: self.actions.iter().map(|item| item.clone_box()).collect(),
            constants: self.constants.clone(),
            function_name: self.function_name.clone(),
            param_names: self.param_names.clone(),
            reg_names: self.reg_names.clone(),
            calculated_function_name: self
                .calculated_function_name
                .as_ref()
                .map(|item| item.clone_box()),
            has_eval: self.has_eval,
            reg_start: self.reg_start,
            variables: self.variables.iter().map(|item| item.clone_box()).collect(),
            inner_functions: self.inner_functions.clone(),
            param_positions: self.param_positions.clone(),
            param_registers: self.param_registers.clone(),
        }
    }
}

impl FunctionActionItem {
    /// Constructs an empty function (Java no-arg
    /// constructor; null Java lists map to empty).
    #[must_use]
    pub fn new_empty() -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(None, None, PRECEDENCE_PRIMARY),
            is_getter: false,
            is_setter: false,
            actions: Vec::new(),
            constants: std::rc::Rc::from(Vec::new()),
            function_name: String::new(),
            param_names: Vec::new(),
            reg_names: HashMap::new(),
            calculated_function_name: None,
            has_eval: false,
            reg_start: 0,
            variables: Vec::new(),
            inner_functions: std::rc::Rc::new(Vec::new()),
            param_positions: Vec::new(),
            param_registers: None,
        }
    }

    /// Full constructor (Java explicit constructor).
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the Java constructor arity"
    )]
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        function_name: String,
        param_names: Vec<String>,
        reg_names: HashMap<i32, String>,
        actions: Vec<Box<dyn GraphTargetItem>>,
        constants: Vec<String>,
        reg_start: i32,
        variables: Vec<Box<dyn GraphTargetItem>>,
        inner_functions: Vec<FunctionActionItem>,
        has_eval: bool,
        param_positions: Vec<i32>,
        param_registers: Option<Vec<i32>>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            is_getter: false,
            is_setter: false,
            actions,
            constants: std::rc::Rc::from(constants),
            function_name,
            param_names,
            reg_names,
            calculated_function_name: None,
            has_eval,
            reg_start,
            variables,
            inner_functions: std::rc::Rc::new(inner_functions),
            param_positions,
            param_registers,
        }
    }

    /// Inner functions collected from a functions map
    /// (Java `translateContainer` funcList build).
    #[must_use]
    pub fn inner_functions_from(
        functions: &std::collections::HashMap<String, Box<dyn GraphTargetItem>>,
    ) -> Vec<FunctionActionItem> {
        functions
            .values()
            .filter_map(|value| value.as_any().downcast_ref::<FunctionActionItem>().cloned())
            .collect()
    }

    /// Adds a variable (Java `addVariable`).
    pub fn add_variable(&mut self, variable: Box<dyn GraphTargetItem>) {
        self.variables.push(variable);
    }

    /// Variables (Java `getVariables`).
    #[must_use]
    pub fn get_variables(&self) -> &[Box<dyn GraphTargetItem>] {
        &self.variables
    }

    /// Inner functions (Java `getInnerFunctions`).
    #[must_use]
    pub fn get_inner_functions(&self) -> &[FunctionActionItem] {
        &self.inner_functions
    }

    fn printed_name(&self, local_data: &LocalData) -> String {
        match &self.calculated_function_name {
            Some(item) => to_string_no_quotes_text(item.as_ref(), local_data),
            None => self.function_name.clone(),
        }
    }

    fn function_name_tokens(
        &self,
        local_data: &LocalData,
    ) -> crate::graph::item_tokens::ItemTokens {
        let mut fname = match &self.calculated_function_name {
            Some(item) => to_string_no_quotes_text(item.as_ref(), local_data),
            None => self.function_name.clone(),
        };
        if self.is_getter && fname.starts_with("__get__") {
            fname = fname[7..].to_string();
        }
        if self.is_setter && fname.starts_with("__set__") {
            fname = fname[7..].to_string();
        }
        let text = if is_valid_name(&fname, &[]) {
            fname
        } else {
            print_identifier(&fname)
        };
        crate::graph::item_tokens::ItemTokens::literal_as2(&format!(" {text}"))
    }
}

impl GraphTargetItem for FunctionActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        // Java visit = visitNoBlock + visitAll(actions).
        if let Some(calculated) = &self.calculated_function_name {
            visitor.visit(calculated.as_ref());
        }
        visitor.visit_all(&self.actions);
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret: Vec<GraphSourceItemPos> = Vec::new();
        if let Some(src) = &self.base().src {
            ret.push(GraphSourceItemPos::new(src.clone(), self.get_pos()));
        }
        ret.extend(
            self.base()
                .more_src
                .iter()
                .map(|pos| GraphSourceItemPos::new(pos.item.clone(), pos.pos)),
        );
        for action in &self.actions {
            ret.extend(action.get_needed_sources());
        }
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let _name = self.printed_name(local_data);
        let kind_toks: &str = match (self.is_getter, self.is_setter) {
            (true, true) => " get set",
            (true, false) => " get",
            (false, true) => " set",
            (false, false) => "",
        };
        let name_toks: String =
            if self.calculated_function_name.is_some() || !self.function_name.is_empty() {
                self.function_name_tokens(local_data).render_as2()
            } else {
                String::new()
            };
        let params: Vec<String> = self
            .param_names
            .iter()
            .enumerate()
            .map(|(index, pname)| {
                let resolved = if pname.is_empty() {
                    match &self.param_registers {
                        Some(registers) => registers
                            .get(index)
                            .map_or_else(String::new, |reg| RegisterNumber::new(*reg).translate()),
                        None => RegisterNumber::new(
                            self.reg_start + i32::try_from(index).unwrap_or(i32::MAX),
                        )
                        .translate(),
                    }
                } else {
                    pname.clone()
                };
                if is_valid_name(&resolved, &[]) {
                    resolved
                } else {
                    print_identifier(&resolved)
                }
            })
            .collect();
        // Java scope swap (forFunction) around the body.
        let mut owned = local_data.clone();
        let scoped = owned
            .as2_class_member_scope
            .as_ref()
            .map(|s| s.for_function(self));
        owned.as2_class_member_scope = scoped;
        let body_toks = Graph::graph_to_tokens(&self.actions, &owned).render_as2();
        ItemTokens::literal_as2(&format!(
            "function{kind_toks}{name_toks}({}) {}",
            params.join(", "),
            crate::graph::item_tokens::braced_text(&body_toks)
        ))
    }

    fn get_result(&self) -> Option<EcmaValue> {
        // Java: last action's ReturnActionItem value
        // result, else 0. A null return value yields
        // null upstream (NPE in Java's caller-free
        // form); the port returns the fallback 0.
        if let Some(last) = self.actions.last()
            && let Some(ret) = last.as_any().downcast_ref::<ReturnActionItem>()
            && let Some(value) = ret.value()
        {
            return value.get_result();
        }
        Some(EcmaValue::Number(0.0))
    }

    fn needs_semicolon(&self) -> bool {
        false
    }

    fn needs_new_line(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }
}

impl ActionItem for FunctionActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for FunctionActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
