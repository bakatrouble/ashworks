// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `ActionSecondPassData` and
//! `ActionSecondPassContext`: the AS1/2 switch
//! second-pass payload (`GraphPart` lists + case
//! expressions) and the thread-local coordination
//! context across nested container graphs.
//!
//! Documented deviations: Java keys graphs and
//! external labels by action *identity*; the port's
//! actions are cloned at list boundaries (see the
//! `action_graph_source` module doc), so keys and
//! labels compare by action address instead.
//! `GraphKey` keeps Java's hash shape over those
//! addresses.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::graph::graph::print_state::format_address;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::second_pass_data::SecondPassData;

use super::action_graph_source::SharedActions;

/// AS1/2 second-pass payload (Java
/// `ActionSecondPassData extends SecondPassData`).
pub struct ActionSecondPassData {
    /// Base switch cases/breaks (Java superclass fields).
    pub base: SecondPassData,
    /// Parts for each switch statement (Java
    /// `switchParts`).
    pub switch_parts: Vec<Vec<GraphPartRef>>,
    /// On-false parts for each switch statement
    /// (Java `switchOnFalseParts`).
    pub switch_on_false_parts: Vec<Vec<GraphPartRef>>,
    /// Case expressions for each switch statement
    /// (Java `switchCaseExpressions`).
    pub switch_case_expressions: Vec<Vec<Box<dyn GraphTargetItem>>>,
}

impl ActionSecondPassData {
    /// Constructs empty payload (Java field defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: SecondPassData::new(),
            switch_parts: Vec::new(),
            switch_on_false_parts: Vec::new(),
            switch_case_expressions: Vec::new(),
        }
    }

    /// Clones the payload (Java shares the object;
    /// the port clones at ownership boundaries).
    #[must_use]
    pub fn clone_payload(&self) -> Self {
        Self {
            base: self.base.clone(),
            switch_parts: self.switch_parts.clone(),
            switch_on_false_parts: self.switch_on_false_parts.clone(),
            switch_case_expressions: self
                .switch_case_expressions
                .iter()
                .map(|exprs| exprs.iter().map(|item| item.clone_box()).collect())
                .collect(),
        }
    }
}

impl Default for ActionSecondPassData {
    fn default() -> Self {
        Self::new()
    }
}

/// Graph identity key (Java `ActionSecondPassContext.GraphKey`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GraphKey {
    first_action_address: Option<i64>,
    start_action_address: Option<i64>,
    last_action_address: Option<i64>,
    size: usize,
    start_ip: i32,
    path: String,
}

impl GraphKey {
    /// Builds a key over a code list (Java `getKey`).
    #[must_use]
    pub fn new(code: &SharedActions, start_ip: i32, path: &str) -> Self {
        let borrowed = code.borrow();
        let address_at = |index: usize| borrowed.get(index).map(|a| a.get_address());
        let last_index = borrowed.len().saturating_sub(1);
        let start_index = usize::try_from(start_ip).ok();
        Self {
            first_action_address: address_at(0),
            start_action_address: start_index.and_then(&address_at),
            last_action_address: if borrowed.is_empty() {
                None
            } else {
                address_at(last_index)
            },
            size: borrowed.len(),
            start_ip,
            path: path.to_string(),
        }
    }
}

/// Second-pass coordination context (Java
/// `ActionSecondPassContext`, thread-local).
pub struct ActionSecondPassContext {
    data: RefCell<HashMap<GraphKey, ActionSecondPassData>>,
    external_labels: RefCell<Vec<(i64, String)>>,
    collecting: RefCell<bool>,
}

thread_local! {
    static CURRENT: RefCell<Option<Rc<ActionSecondPassContext>>> = const { RefCell::new(None) };
}

impl ActionSecondPassContext {
    /// Opens a context and installs it as current
    /// (Java `open`).
    #[must_use]
    pub fn open() -> Rc<Self> {
        let context = Rc::new(Self {
            data: RefCell::new(HashMap::new()),
            external_labels: RefCell::new(Vec::new()),
            collecting: RefCell::new(true),
        });
        CURRENT.with(|current| {
            *current.borrow_mut() = Some(context.clone());
        });
        context
    }

    /// The current context, if any (Java `current`).
    #[must_use]
    pub fn current() -> Option<Rc<Self>> {
        CURRENT.with(|current| current.borrow().clone())
    }

    /// Removes the current context (Java `close`).
    pub fn close() {
        CURRENT.with(|current| {
            *current.borrow_mut() = None;
        });
    }

    /// Whether collecting (Java `isCollecting`).
    #[must_use]
    pub fn is_collecting(&self) -> bool {
        *self.collecting.borrow()
    }

    /// Starts collecting (Java `startCollecting`).
    pub fn start_collecting(&self) {
        *self.collecting.borrow_mut() = true;
    }

    /// Starts rendering (Java `startRendering`).
    pub fn start_rendering(&self) {
        *self.collecting.borrow_mut() = false;
    }

    /// Key for a graph (Java `getKey`).
    #[must_use]
    pub fn get_key(code: &SharedActions, start_ip: i32, path: &str) -> GraphKey {
        GraphKey::new(code, start_ip, path)
    }

    /// Stores payload under a key (Java `put`).
    pub fn put(&self, key: GraphKey, data: ActionSecondPassData) {
        self.data.borrow_mut().insert(key, data);
    }

    /// Payload under a key (Java `get`).
    #[must_use]
    pub fn get(&self, key: &GraphKey) -> Option<ActionSecondPassData> {
        self.data
            .borrow()
            .get(key)
            .map(ActionSecondPassData::clone_payload)
    }

    /// Registers (or returns) the external label for
    /// an action (Java `registerExternalLabel`).
    #[must_use]
    pub fn register_external_label(
        &self,
        action: &dyn crate::graph::graph_source_item::GraphSourceItem,
    ) -> String {
        let address = action.get_address();
        let mut labels = self.external_labels.borrow_mut();
        if let Some((_, label)) = labels.iter().find(|(addr, _)| *addr == address) {
            return label.clone();
        }
        let label = format!("addr{}", format_address(address));
        labels.push((address, label.clone()));
        label
    }

    /// External label for an action (Java
    /// `getExternalLabel`).
    #[must_use]
    pub fn get_external_label(
        &self,
        action: &dyn crate::graph::graph_source_item::GraphSourceItem,
    ) -> Option<String> {
        let address = action.get_address();
        self.external_labels
            .borrow()
            .iter()
            .find(|(addr, _)| *addr == address)
            .map(|(_, label)| label.clone())
    }
}
