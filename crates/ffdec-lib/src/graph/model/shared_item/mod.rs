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
//! `TargetBase::value_mut`: while the `Rc` is unique
//! the pointee mutates in place; when shared, a
//! materialized clone (`spare`) takes over mutations
//! for this carrier only.

use std::rc::Rc;

use crate::graph::graph_target_item::GraphTargetItem;

/// `Rc`-shared item carrier (see module doc).
pub struct SharedItem {
    inner: crate::graph::item_arena::ItemRc,
    spare: Option<crate::graph::item_arena::ItemRc>,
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
        if let Some(spare) = self.spare.as_deref() {
            &**spare
        } else {
            &**self.inner
        }
    }

    /// Mutable effective item (copy-on-write; see module doc).
    #[expect(
        clippy::expect_used,
        reason = "unique Rc or spare present by construction (see above)"
    )]
    fn effective_mut(&mut self) -> &mut (dyn GraphTargetItem + 'static) {
        if self.spare.is_none() && Rc::get_mut(&mut self.inner).is_none() {
            self.spare = Some(Rc::new(self.inner.clone_box()));
        }
        if matches!(&self.spare, Some(spare) if Rc::strong_count(spare) > 1) {
            self.spare = Some(Rc::new(self.effective().clone_box()));
        }
        if let Some(spare) = self.spare.as_mut() {
            return &mut **Rc::get_mut(spare).expect("unique spare present");
        }
        &mut **Rc::get_mut(&mut self.inner).expect("unique or spare present")
    }
}

impl Clone for SharedItem {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            spare: self.spare.clone(),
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
