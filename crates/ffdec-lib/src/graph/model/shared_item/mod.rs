// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared (`Rc`-held) graph target item carrier.
//!
//! Java items are references: pushing an existing item
//! onto the translate stack aliases it. This carrier
//! wraps the `Rc` already stored for wrapped values
//! (`TargetBase.value`) and delegates every trait
//! operation to the pointee (`as_any` forwards, so
//! downcasts keep working); arena copies are shallow.
//!
//! Mutation goes copy-on-write, mirroring
//! `TargetBase::value_mut`: the pointee slot is shared,
//! so the first mutation materializes a mapped deep copy
//! (`spare`, an owned box) that takes over mutations for
//! this carrier only.

/// `Rc`-shared item carrier (see module doc).
pub struct SharedItem {
    inner: crate::graph::item_arena::ItemRc,
    spare: Option<crate::graph::item_arena::ItemBox>,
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
    #[expect(clippy::expect_used, reason = "creation sites run inside a unit arena")]
    pub fn new(inner: crate::graph::item_arena::ItemRc) -> Self {
        let inner = inner.shared_inner_rc().unwrap_or(inner);
        // Eager COW spare: shallow top-node copy of the
        // pointee, materialized here (creation sites do not
        // hold the arena borrow) so `effective_mut` never
        // needs an arena borrow.
        let spare = {
            let arena = crate::graph::item_arena::current_arena()
                .expect("unit arena installed for SharedItem spare");
            let mut arena = arena.borrow_mut();
            let id = inner.arena_shallow_copy(&mut arena);
            arena.take_box(id)
        };
        Self {
            inner,
            spare: Some(spare),
        }
    }

    /// The effective item (materialized spare when a
    /// mutation diverged this carrier, else the pointee).
    fn effective(&self) -> &crate::graph::item_arena::DynItem<'static> {
        if let Some(spare) = &self.spare {
            &**spare
        } else {
            &**self.inner
        }
    }

    /// Mutable effective item (copy-on-write; see module doc).
    #[expect(clippy::expect_used, reason = "spare just materialized above")]
    fn effective_mut(&mut self) -> &mut crate::graph::item_arena::DynItem<'static> {
        &mut **self
            .spare
            .as_mut()
            .expect("spare materialized eagerly by new()")
    }
}

impl SharedItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` impl).
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "clones resolve in the installed unit arena"
    )]
    pub fn arena_copy(&self) -> Self {
        let spare = self.spare.as_ref().map(|spare| {
            let arena = crate::graph::item_arena::current_arena()
                .expect("unit arena installed for SharedItem clone");
            let mut arena = arena.borrow_mut();
            let id = spare.as_ref().arena_shallow_copy(&mut arena);
            arena.take_box(id)
        });
        Self {
            inner: self.inner.clone(),
            spare,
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
