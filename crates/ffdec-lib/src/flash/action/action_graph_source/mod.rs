// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.action.ActionGraphSource`:
//! the `GraphSource` over an AS1/2 action list.
//!
//! Documented deviations:
//! - The action list and registry maps are shared
//!   `Rc<RefCell<...>>` cells (Java shares the list/map
//!   references with `ActionGraph`).
//! - `translatePart` delegates to
//!   `Action.actionsPartToTree` (ported in
//!   `action_graph::parts_to_tree`, slice 6e-73)
//!   when the graph carries `ActionGraph` hooks;
//!   otherwise the minimal sequential delegation to
//!   each action's `translate` hook stands.
//! - `insToString` returns the Java `toString` form
//!   (Java's default `getASMSource`); PCODE ASM export
//!   lands with the AS2 export slice.
//! - `adr2pos(adr, nearest)` ignores `nearest` exactly
//!   as upstream (the Java 2-arg form always walks to
//!   the nearest address); the SEVERE log lines are
//!   dropped (no logger port).
//! - Out-of-range `get`/`pos2adr` panic (Java
//!   `IndexOutOfBoundsException`), as in
//!   `Avm2GraphSource`.
//! - The address cache is rebuilt lazily and not
//!   invalidated by `set`, as upstream.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

mod action_source_trait;

use super::action::Action;
use super::action_list::ActionList;
use crate::graph::item_arena::ItemId;

/// Shared action list cell (Java `List<Action>`).
pub type SharedActions = Rc<RefCell<Vec<Box<dyn Action>>>>;
/// Shared register-name map cell (Java `regNames`).
pub type SharedRegNames = Rc<RefCell<HashMap<i32, String>>>;
/// Shared variable/function map cell (Java
/// `variables`/`functions`).
pub type SharedActionItems = Rc<RefCell<HashMap<String, ItemId>>>;

/// AS2 graph source (Java `ActionGraphSource`).
pub struct ActionGraphSource {
    /// Action list (Java `actions`).
    pub actions: SharedActions,
    complete_actions: RefCell<SharedActions>,
    /// SWF version (Java `version`).
    pub version: i32,
    /// Register names (Java `registerNames`).
    pub register_names: SharedRegNames,
    /// Variables (Java `variables`).
    pub variables: SharedActionItems,
    /// Functions (Java `functions`).
    pub functions: SharedActionItems,
    /// Inside a DoInitAction script (Java
    /// `insideDoInitAction`).
    pub inside_do_init_action: bool,
    path: String,
    charset: String,
    start_ip: i32,
    pos_cache: RefCell<Option<Vec<i64>>>,
}

impl std::fmt::Debug for ActionGraphSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActionGraphSource")
            .field("actions_count", &self.actions.borrow().len())
            .field("version", &self.version)
            .field("inside_do_init_action", &self.inside_do_init_action)
            .field("path", &self.path)
            .field("charset", &self.charset)
            .field("start_ip", &self.start_ip)
            .finish_non_exhaustive()
    }
}

/// Read-only inputs of [`from_actions`].
pub struct FromActionsInputs<'a> {
    pub path: &'a str,
    pub inside_do_init_action: bool,
    pub actions: Vec<Box<dyn Action>>,
    pub version: i32,
    pub register_names: SharedRegNames,
    pub variables: SharedActionItems,
    pub functions: SharedActionItems,
    pub charset: &'a str,
}

/// Read-only inputs of [`new`].
pub struct ActionGraphSourceInputs<'a> {
    pub path: &'a str,
    pub inside_do_init_action: bool,
    pub actions: SharedActions,
    pub version: i32,
    pub register_names: SharedRegNames,
    pub variables: SharedActionItems,
    pub functions: SharedActionItems,
    pub charset: &'a str,
}

impl ActionGraphSource {
    /// Constructs the source (Java constructor; the
    /// complete-actions list starts aliased to
    /// `actions`).
    #[must_use]
    pub fn new(start_ip: i32, inputs: &ActionGraphSourceInputs<'_>) -> Self {
        let path = inputs.path;
        let inside_do_init_action = inputs.inside_do_init_action;
        let actions = inputs.actions.clone();
        let version = inputs.version;
        let register_names = inputs.register_names.clone();
        let variables = inputs.variables.clone();
        let functions = inputs.functions.clone();
        let charset = inputs.charset;

        Self {
            complete_actions: RefCell::new(actions.clone()),
            actions,
            version,
            register_names,
            variables,
            functions,
            inside_do_init_action,
            path: path.to_string(),
            charset: charset.to_string(),
            start_ip,
            pos_cache: RefCell::new(None),
        }
    }

    /// Constructs from an owned action vector (the
    /// reader's `ActionList` form).
    #[must_use]
    pub fn from_actions(start_ip: i32, inputs: FromActionsInputs<'_>) -> Self {
        let path = inputs.path;
        let inside_do_init_action = inputs.inside_do_init_action;
        let actions = inputs.actions;
        let version = inputs.version;
        let register_names = inputs.register_names.clone();
        let variables = inputs.variables.clone();
        let functions = inputs.functions.clone();
        let charset = inputs.charset;

        Self::new(
            start_ip,
            &ActionGraphSourceInputs {
                path,
                inside_do_init_action,
                actions: Rc::new(RefCell::new(actions)),
                version,
                register_names,
                variables,
                functions,
                charset,
            },
        )
    }

    /// Constructs from a reader [`ActionList`]
    /// (version/charset taken from the list).
    #[must_use]
    pub fn from_action_list(
        path: &str,
        inside_do_init_action: bool,
        list: ActionList,
        register_names: SharedRegNames,
        variables: SharedActionItems,
        functions: SharedActionItems,
        start_ip: i32,
    ) -> Self {
        let version = list.version;
        let charset = list.charset.clone();
        Self::from_actions(
            start_ip,
            FromActionsInputs {
                path,
                inside_do_init_action,
                actions: list.actions,
                version,
                register_names,
                variables,
                functions,
                charset: &charset,
            },
        )
    }

    /// The action list handle (Java `getActions`
    /// returns the live list).
    #[must_use]
    pub fn get_actions(&self) -> SharedActions {
        self.actions.clone()
    }

    /// The complete-actions handle (Java
    /// `getCompleteActions`).
    #[must_use]
    pub fn get_complete_actions(&self) -> SharedActions {
        self.complete_actions.borrow().clone()
    }

    /// Replaces the complete-actions list (Java
    /// `setCompleteActions`).
    pub fn set_complete_actions(&self, complete: SharedActions) {
        *self.complete_actions.borrow_mut() = complete;
    }

    /// Variables handle (Java `getVariables`).
    #[must_use]
    pub fn get_variables(&self) -> SharedActionItems {
        self.variables.clone()
    }

    /// Script path (Java `getPath`).
    #[must_use]
    pub fn get_path(&self) -> &str {
        &self.path
    }

    /// Charset (Java `getCharset`).
    #[must_use]
    pub fn get_charset(&self) -> &str {
        &self.charset
    }

    /// Replaces the action at `pos` (Java `set`;
    /// panics out of range like Java's `List.set`).
    pub fn set(&self, pos: i32, action: Box<dyn Action>) {
        let index = usize::try_from(pos).unwrap_or(usize::MAX);
        self.actions.borrow_mut()[index] = action;
    }

    fn ensure_cache(&self) {
        if self.pos_cache.borrow().is_none() {
            let cache: Vec<i64> = self
                .actions
                .borrow()
                .iter()
                .map(|action| action.get_address())
                .collect();
            *self.pos_cache.borrow_mut() = Some(cache);
        }
    }
}
