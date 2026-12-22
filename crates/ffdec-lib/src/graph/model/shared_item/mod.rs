// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared (`Rc`-held) graph target item carrier.
//!
//! Java items are references: pushing an existing item
//! onto the translate stack aliases it. This carrier
//! wraps the `Rc` already stored for wrapped values
//! (`TargetBase.value`) and delegates every trait
//! operation to the pointee (`as_any` forwards, so
//! downcasts keep working); `clone_box` is shallow.
//!
//! Mutation goes copy-on-write, mirroring
//! `TargetBase::value_mut`: the pointee slot is shared,
//! so the first mutation materializes a mapped deep copy
//! (`spare`, an owned box) that takes over mutations for
//! this carrier only.

use crate::graph::graph_target_item::GraphTargetItem;

/// `Rc`-shared item carrier (see module doc).
pub struct SharedItem {
    inner: crate::graph::item_arena::ItemRc,
    spare: Option<Box<dyn GraphTargetItem>>,
}

impl SharedItem {
    /// Wraps an arena slot by id (shares the slot, no clone).
    #[must_use]
    pub fn new_id(id: crate::graph::item_arena::ItemId) -> Self {
        Self::new(crate::graph::unit_arena::must_rc(id))
    }

    /// Wraps an already-`Rc`-shared item, flattening
    /// carrier-of-carrier chains (each wrap would
    /// otherwise add a delegation level).
    #[must_use]
    pub fn new(inner: crate::graph::item_arena::ItemRc) -> Self {
        if let Some(flat) = inner.shared_inner_rc() {
            return Self {
                inner: flat,
                spare: None,
            };
        }
        Self { inner, spare: None }
    }

    /// The effective item (materialized spare when a
    /// mutation diverged this carrier, else the pointee).
    fn effective(&self) -> &(dyn GraphTargetItem + 'static) {
        if let Some(spare) = &self.spare {
            &**spare
        } else {
            &**self.inner
        }
    }

    /// Mutable effective item (copy-on-write; see module doc).
    #[expect(clippy::expect_used, reason = "spare just materialized above")]
    fn effective_mut(&mut self) -> &mut (dyn GraphTargetItem + 'static) {
        if self.spare.is_none() {
            // Shallow top-node copy via clone_box (no arena
            // borrow taken: callers may already hold the
            // arena borrow via `with_item_mut` when reaching
            // `base_mut`).
            self.spare = Some(self.inner.clone_box());
        }
        &mut **self.spare.as_mut().expect("spare just materialized")
    }
}

impl Clone for SharedItem {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            spare: self.spare.as_ref().map(|spare| spare.clone_box()),
        }
    }
}

impl std::fmt::Debug for SharedItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharedItem")
            .field("inner", &self.inner)
            .field("spare", &self.spare)
            .finish()
    }
}

mod target_impl;
