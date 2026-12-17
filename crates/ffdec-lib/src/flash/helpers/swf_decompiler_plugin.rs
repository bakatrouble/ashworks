// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `SWFDecompilerPlugin` +
//! `SWFDecompilerListener`/`SWFDecompilerAdapter`:
//! listener registry + the `fireAvm2CodeRemoveTraps`
//! dispatch used by `AVM2Code.removeTraps`, plus
//! the remaining listener fire points.
//!
//! Documented deviations: Java's per-listener
//! catch-and-log (rethrowing only ThreadDeath/
//! InterruptedException) has no port equivalent —
//! listener panics propagate. JVM plugin loading
//! (`loadPlugins`/`loadPlugin` compiled/source
//! Java classes) is not ported.

use std::cell::RefCell;
use std::rc::Rc;

use abc::structured::{Abc, MethodBody, Trait};

use crate::flash::action::action_list::ActionList;
use crate::flash::swf::Swf;
use crate::graph::graph_target_item::GraphTargetItem;

/// Decompiler plugin listener (Java
/// `SWFDecompilerListener`; Java adapter = these
/// defaults).
pub trait SWFDecompilerListener {
    /// File-proxy hook (Java `proxyFileCatched`);
    /// `None` = keep the input (Java `null`).
    fn proxy_file_catched(&self, _data: &[u8]) -> Option<Vec<u8>> {
        None
    }

    /// SWF-parsed hook (Java `swfParsed`).
    fn swf_parsed(&self, _swf: &Swf) {}

    /// Action-list-parsed hook (Java
    /// `actionListParsed`).
    fn action_list_parsed(&self, _actions: &mut ActionList, _swf: &Swf) {}

    /// Action-tree-created hook (Java
    /// `actionTreeCreated`).
    fn action_tree_created(&self, _tree: &mut Vec<Box<dyn GraphTargetItem>>, _swf: &Swf) {}

    /// ABC-parsed hook (Java `abcParsed`).
    fn abc_parsed(&self, _abc: &Rc<Abc>, _swf: &Swf) {}

    /// Method-body-parsed hook (Java
    /// `methodBodyParsed`).
    fn method_body_parsed(&self, _abc: &Rc<Abc>, _body: &mut MethodBody, _swf: &Swf) {}

    /// AVM2 trap-removal hook (Java
    /// `avm2CodeRemoveTraps`).
    #[allow(
        clippy::too_many_arguments,
        reason = "Java listener arity mirrors the upstream signature"
    )]
    fn avm2_code_remove_traps(
        &self,
        _path: &str,
        _class_index: i32,
        _is_static: bool,
        _script_index: i32,
        _abc: &Rc<Abc>,
        _trait_: Option<&Trait>,
        _method_info: i32,
        _body: &mut MethodBody,
    ) {
    }

    /// Action-list-parsed hook (Java
    /// `actionListParsed`); cleansers such as the
    /// DefineFunction push-register cleaner override
    /// it. `swf` is `None` where Java passes null.
    fn action_list_parsed(&self, _actions: &mut ActionList, _swf: Option<&Swf>) {}

    /// Action-tree-created hook (Java
    /// `actionTreeCreated`); the AS1/2 deobfuscator
    /// strips a leading `false` push here. `swf` is
    /// `None` where Java passes null.
    fn action_tree_created(
        &self,
        _tree: &mut Vec<Box<dyn crate::graph::graph_target_item::GraphTargetItem>>,
        _swf: Option<&Swf>,
    ) {
    }
}

thread_local! {
    static LISTENERS: RefCell<Vec<Rc<dyn SWFDecompilerListener>>> =
        const { RefCell::new(Vec::new()) };
    static CUSTOM_PARAMETERS: RefCell<Vec<String>> =
        const { RefCell::new(Vec::new()) };
}

/// Registers a listener (Java `addListener`).
pub fn add_listener(listener: Rc<dyn SWFDecompilerListener>) {
    LISTENERS.with(|listeners| listeners.borrow_mut().push(listener));
}

/// Removes all listeners (Java
/// `removeListeners`-style reset used by tests).
pub fn clear_listeners() {
    LISTENERS.with(|listeners| listeners.borrow_mut().clear());
}

/// Custom plugin parameters (Java static
/// `customParameters`).
#[must_use]
pub fn custom_parameters() -> Vec<String> {
    CUSTOM_PARAMETERS.with(|params| params.borrow().clone())
}

/// Sets custom plugin parameters (Java static
/// `customParameters` assignment).
pub fn set_custom_parameters(params: Vec<String>) {
    CUSTOM_PARAMETERS.with(|cell| *cell.borrow_mut() = params);
}

/// Snapshots the listener registry.
fn snapshot() -> Vec<Rc<dyn SWFDecompilerListener>> {
    LISTENERS.with(|listeners| listeners.borrow().clone())
}

/// Fires `proxyFileCatched` chain (Java
/// `fireProxyFileCatched`); returns the last
/// replacement, or `None` when unchanged.
#[must_use]
pub fn fire_proxy_file_catched(data: &[u8]) -> Option<Vec<u8>> {
    let mut result: Option<Vec<u8>> = None;
    for listener in &snapshot() {
        let input = result.as_deref().unwrap_or(data);
        if let Some(replacement) = listener.proxy_file_catched(input) {
            result = Some(replacement);
        }
    }
    result
}

/// Fires `swfParsed` (Java `fireSwfParsed`);
/// returns whether any listener exists.
#[must_use]
pub fn fire_swf_parsed(swf: &Swf) -> bool {
    let listeners = snapshot();
    let has_listeners = !listeners.is_empty();
    for listener in &listeners {
        listener.swf_parsed(swf);
    }
    has_listeners
}

/// Fires `actionListParsed` (Java
/// `fireActionListParsed`); returns whether any
/// listener exists.
#[must_use]
pub fn fire_action_list_parsed(actions: &mut ActionList, swf: &Swf) -> bool {
    let listeners = snapshot();
    let has_listeners = !listeners.is_empty();
    for listener in &listeners {
        listener.action_list_parsed(actions, swf);
    }
    has_listeners
}

/// Fires `actionTreeCreated` (Java
/// `fireActionTreeCreated`); returns whether any
/// listener exists.
#[must_use]
pub fn fire_action_tree_created(tree: &mut Vec<Box<dyn GraphTargetItem>>, swf: &Swf) -> bool {
    let listeners = snapshot();
    let has_listeners = !listeners.is_empty();
    for listener in &listeners {
        listener.action_tree_created(tree, swf);
    }
    has_listeners
}

/// Fires `abcParsed` (Java `fireAbcParsed`);
/// returns whether any listener exists.
#[must_use]
pub fn fire_abc_parsed(abc: &Rc<Abc>, swf: &Swf) -> bool {
    let listeners = snapshot();
    let has_listeners = !listeners.is_empty();
    for listener in &listeners {
        listener.abc_parsed(abc, swf);
    }
    has_listeners
}

/// Fires `methodBodyParsed` (Java
/// `fireMethodBodyParsed`); returns whether any
/// listener exists.
#[must_use]
pub fn fire_method_body_parsed(abc: &Rc<Abc>, body: &mut MethodBody, swf: &Swf) -> bool {
    let listeners = snapshot();
    let has_listeners = !listeners.is_empty();
    for listener in &listeners {
        listener.method_body_parsed(abc, body, swf);
    }
    has_listeners
}

/// Fires `avm2CodeRemoveTraps` on all listeners
/// (Java `fireAvm2CodeRemoveTraps`); returns
/// whether any listener exists.
#[allow(
    clippy::too_many_arguments,
    reason = "Java fire arity mirrors the upstream signature"
)]
pub fn fire_avm2_code_remove_traps(
    path: &str,
    class_index: i32,
    is_static: bool,
    script_index: i32,
    abc: &Rc<Abc>,
    trait_: Option<&Trait>,
    method_info: i32,
    body: &mut MethodBody,
) -> bool {
    let listeners = snapshot();
    let has_listeners = !listeners.is_empty();
    for listener in &listeners {
        listener.avm2_code_remove_traps(
            path,
            class_index,
            is_static,
            script_index,
            abc,
            trait_,
            method_info,
            body,
        );
    }
    has_listeners
}

/// Fires `actionTreeCreated` on all listeners
/// (Java `fireActionTreeCreated`); returns whether
/// any listener exists.
pub fn fire_action_tree_created(
    tree: &mut Vec<Box<dyn crate::graph::graph_target_item::GraphTargetItem>>,
    swf: Option<&Swf>,
) -> bool {
    let listeners: Vec<Rc<dyn SWFDecompilerListener>> =
        LISTENERS.with(|listeners| listeners.borrow().clone());
    let has_listeners = !listeners.is_empty();
    for listener in &listeners {
        listener.action_tree_created(tree, swf);
    }
    has_listeners
}

/// Fires `actionListParsed` on all listeners
/// (Java `fireActionListParsed`); returns whether
/// any listener exists.
pub fn fire_action_list_parsed(actions: &mut ActionList, swf: Option<&Swf>) -> bool {
    let listeners: Vec<Rc<dyn SWFDecompilerListener>> =
        LISTENERS.with(|listeners| listeners.borrow().clone());
    let has_listeners = !listeners.is_empty();
    for listener in &listeners {
        listener.action_list_parsed(actions, swf);
    }
    has_listeners
}
