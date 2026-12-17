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

use crate::graph::graph_source_item::GraphSourceItem;

use super::action::Action;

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
}
