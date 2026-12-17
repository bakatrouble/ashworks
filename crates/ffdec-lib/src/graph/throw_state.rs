// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.ThrowState`: state of a
//! throwing exception in a method. Java equality/hash are by
//! `exceptionId` only. Java `Set<GraphPart>` fields become
//! `Vec<GraphPartRef>` with [`crate::graph::graph_part::contains_part`]
//! membership (Java set equality is `GraphPart.equals`).

use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};

/// State of throwing exception in a method (Java `ThrowState`).
#[derive(Debug, Clone)]
pub struct ThrowState {
    /// Exception id (Java `exceptionId`).
    pub exception_id: i32,
    /// Throw state (Java `state`).
    pub state: i32,
    /// Throwing parts (Java `throwingParts`).
    pub throwing_parts: Vec<GraphPartRef>,
    /// Target part (Java `targetPart`).
    pub target_part: Option<GraphPartRef>,
    /// Start part (Java `startPart`).
    pub start_part: Option<GraphPartRef>,
    /// Catch parts (Java `catchParts`).
    pub catch_parts: Vec<GraphPartRef>,
}

impl ThrowState {
    /// Constructs a throw state for `exception_id`.
    #[must_use]
    pub fn new(exception_id: i32) -> Self {
        Self {
            exception_id,
            state: 0,
            throwing_parts: Vec::new(),
            target_part: None,
            start_part: None,
            catch_parts: Vec::new(),
        }
    }

    /// Adds a throwing part if absent (Java set `throwingParts.add`).
    pub fn add_throwing_part(&mut self, part: GraphPartRef) {
        if !contains_part(&self.throwing_parts, &part) {
            self.throwing_parts.push(part);
        }
    }

    /// Adds a catch part if absent (Java set `catchParts.add`).
    pub fn add_catch_part(&mut self, part: GraphPartRef) {
        if !contains_part(&self.catch_parts, &part) {
            self.catch_parts.push(part);
        }
    }

    /// Whether `part` is recorded as throwing (Java
    /// `throwingParts.contains(part)`).
    pub fn is_throwing(&self, part: &GraphPartRef) -> bool {
        contains_part(&self.throwing_parts, part)
    }

    /// Java `hashCode()`: `97 * 3 + exceptionId`.
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        97 * 3 + self.exception_id
    }

    /// Java `equals`: by `exceptionId` only.
    #[must_use]
    pub fn state_eq(&self, other: &ThrowState) -> bool {
        self.exception_id == other.exception_id
    }

    /// Whether target equals `part` (Java `targetPart == part`
    /// call sites use `equals` on parts in practice).
    pub fn target_eq(&self, part: &GraphPartRef) -> bool {
        self.target_part.as_ref().is_some_and(|t| part_eq(t, part))
    }
}

impl Default for ThrowState {
    fn default() -> Self {
        Self::new(0)
    }
}
