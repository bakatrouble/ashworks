// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `SWFDecompilerPlugin` +
//! `SWFDecompilerListener`/`SWFDecompilerAdapter`:
//! listener registry + the
//! `fireAvm2CodeRemoveTraps` dispatch used by
//! `AVM2Code.removeTraps`. Other fire points
//! land with their consumers.

use std::cell::RefCell;
use std::rc::Rc;

use abc::structured::{Abc, MethodBody, Trait};

/// Decompiler plugin listener (Java
/// `SWFDecompilerListener` core surface used
/// by the port; Java adapter = these defaults).
pub trait SWFDecompilerListener {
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
}

thread_local! {
    static LISTENERS: RefCell<Vec<Rc<dyn SWFDecompilerListener>>> =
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
    let listeners: Vec<Rc<dyn SWFDecompilerListener>> =
        LISTENERS.with(|listeners| listeners.borrow().clone());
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
