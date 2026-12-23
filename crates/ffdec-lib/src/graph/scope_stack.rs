// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.ScopeStack`.
//!
//! Java: `TranslateStack` subclass whose path is `"scope"` when
//! empty stacks are allowed, else `null`. Rust: wrapper delegating
//! to an inner [`TranslateStack`] (`DerefMut` for the shared API).

use std::ops::{Deref, DerefMut};

use crate::graph::translate_stack::TranslateStack;

/// Stack for scope (Java `ScopeStack`).
#[derive(Debug)]
pub struct ScopeStack {
    inner: TranslateStack,
}

impl ScopeStack {
    /// Constructs a new scope stack (Java constructors):
    /// path `"scope"` when `allow_empty`, else no path.
    #[must_use]
    pub fn new(allow_empty: bool) -> Self {
        Self {
            inner: TranslateStack::new(if allow_empty {
                Some("scope".to_string())
            } else {
                None
            }),
        }
    }

    /// Constructs a scope stack allowing empty (Java no-arg
    /// constructor, `allowEmpty = true`).
    #[must_use]
    pub fn allowing_empty() -> Self {
        Self::new(true)
    }

    /// The inner translate stack.
    #[must_use]
    pub fn inner(&self) -> &TranslateStack {
        &self.inner
    }

    /// Mutable inner translate stack.
    pub fn translate_stack_mut(&mut self) -> &mut TranslateStack {
        &mut self.inner
    }
}

impl Default for ScopeStack {
    fn default() -> Self {
        Self::allowing_empty()
    }
}

impl Deref for ScopeStack {
    type Target = TranslateStack;

    fn deref(&self) -> &TranslateStack {
        &self.inner
    }
}

impl DerefMut for ScopeStack {
    fn deref_mut(&mut self) -> &mut TranslateStack {
        &mut self.inner
    }
}
