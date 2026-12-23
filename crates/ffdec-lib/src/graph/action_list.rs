// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.flash.action.ActionList`:
//! the ordered action container.
//!
//! Documented deviations: the reader-mutation API
//! (`addAction`/`removeAction(s)`/`fixActionList`,
//! address rewriting in `ActionListReader`) is deferred
//! with the full reader slice; `fileData` starts empty
//! (the reader slice fills it). The container is a plain
//! struct over `Vec<Box<dyn Action>>` (Java `ArrayList`
//! subclass); indexed access returns `Option` where Java
//! would throw.

use std::cell::RefCell;
use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;

use super::action::Action;

/// Shared action list cell (Java `List<Action>`).
pub type SharedActions = Rc<RefCell<Vec<Box<dyn Action>>>>;

/// Ordered action list (Java `ActionList`).
pub struct ActionList {
    /// Actions in order (Java list contents).
    pub actions: Vec<Box<dyn Action>>,
    /// Charset (Java `charset`).
    pub charset: String,
    /// SWF version (Java `version`).
    pub version: i32,
    /// Deobfuscation mode (Java `deobfuscationMode`,
    /// default 0).
    pub deobfuscation_mode: i32,
    /// Backing file bytes (Java `fileData`, filled by
    /// the full reader slice).
    pub file_data: Vec<u8>,
}

impl std::fmt::Debug for ActionList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActionList")
            .field("actions_count", &self.actions.len())
            .field("charset", &self.charset)
            .field("version", &self.version)
            .field("deobfuscation_mode", &self.deobfuscation_mode)
            .field("file_data_len", &self.file_data.len())
            .finish()
    }
}

impl ActionList {
    /// Constructs an empty list (Java `(charset,
    /// version)` constructor).
    #[must_use]
    pub fn new(charset: &str, version: i32) -> Self {
        Self {
            actions: Vec::new(),
            charset: charset.to_string(),
            version,
            deobfuscation_mode: 0,
            file_data: Vec::new(),
        }
    }

    /// Constructs from actions (Java `(Collection,
    /// charset)` constructor; `version` defaults to 0
    /// as in Java's unset int field).
    #[must_use]
    pub fn from_actions(actions: Vec<Box<dyn Action>>, charset: &str) -> Self {
        Self {
            actions,
            charset: charset.to_string(),
            version: 0,
            deobfuscation_mode: 0,
            file_data: Vec::new(),
        }
    }

    /// Number of actions (Java `size()`).
    #[must_use]
    pub fn len(&self) -> usize {
        self.actions.len()
    }

    /// Whether empty (Java `isEmpty()`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }

    /// Action at an index (Java `get(int)`; `None` out
    /// of range where Java throws).
    #[must_use]
    pub fn get(&self, index: i32) -> Option<&dyn Action> {
        let index = usize::try_from(index).ok()?;
        self.actions.get(index).map(|a| &**a)
    }

    /// Address of the action at an index, if present
    /// (Java `get(i).getAddress()` convenience).
    #[must_use]
    pub fn address_at(&self, index: i32) -> Option<i64> {
        self.get(index).map(GraphSourceItem::get_address)
    }

    /// Replaces the contents (Java `setActions`).
    pub fn set_actions(&mut self, actions: Vec<Box<dyn Action>>) {
        self.actions = actions;
    }

    /// Adds an action at an index, renumbering the
    /// list (Java `addAction(index, action)` =
    /// `ActionListReader.addAction(this, index,
    /// action, false, false)`).
    pub fn add_action(&mut self, index: usize, action: Box<dyn Action>) -> bool {
        let charset = self.charset.clone();
        crate::flash::action::reader::mutate::add_action(
            &mut self.actions,
            &charset,
            index,
            action,
            false,
            false,
        )
    }

    /// Removes the action at an index, renumbering
    /// the list (Java `removeAction(index)` =
    /// `ActionListReader.removeAction(this, index,
    /// true)`).
    pub fn remove_action(&mut self, index: usize) -> bool {
        let charset = self.charset.clone();
        crate::flash::action::reader::mutate::remove_action(
            &mut self.actions,
            &charset,
            index,
            true,
        )
    }

    /// Removes `count` actions starting at `index`
    /// (Java `removeAction(index, count)` with its
    /// end-of-list clamp).
    pub fn remove_action_count(&mut self, index: usize, count: usize) {
        let mut count = count;
        if self.actions.len() <= index + count.saturating_sub(1) {
            count = self.actions.len().saturating_sub(index);
        }
        for _ in 0..count {
            self.remove_action(index);
        }
    }
}

/// Converts an action index to its address (Java
/// `Action.ip2adr` static).
#[must_use]
pub fn ip2adr(actions: &[Box<dyn Action>], ip: i32) -> i64 {
    if ip < 0 {
        return 0;
    }
    let index = usize::try_from(ip).unwrap_or(usize::MAX);
    match actions.get(index) {
        Some(action) => action.get_address(),
        None => match actions.last() {
            None => 0,
            Some(last) => last.get_address() + i64::from(last.get_total_action_length()),
        },
    }
}

/// Converts an address to an action index (Java
/// `Action.adr2ip` static).
#[must_use]
pub fn adr2ip(actions: &[Box<dyn Action>], addr: i64) -> i32 {
    for (index, action) in actions.iter().enumerate() {
        if action.get_address() == addr {
            return i32::try_from(index).unwrap_or(i32::MAX);
        }
    }
    if let Some(last) = actions.last() {
        let outpos = last.get_address() + i64::from(last.get_total_action_length());
        if addr == outpos {
            return i32::try_from(actions.len()).unwrap_or(i32::MAX);
        }
    }
    -1
}
