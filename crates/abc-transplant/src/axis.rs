// SPDX-License-Identifier: LGPL-3.0-or-later
//! Axis-typed indices and index remaps.
//!
//! Newtypes keep pool/table axes apart at compile time; `Remap` is the
//! single remap view (shift table, hash permutation, or pool map) with one
//! `apply_*` per axis. `codec::remap_ops` stays the only code rewriter.
use crate::cast;
use std::collections::HashMap;

/// Fresh-wire/app-wire method-table index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MethodIx(pub u32);

/// Fresh-wire/app-wire class-table index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClassIx(pub u32);

/// Wire string-pool index (0 == null).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StringIx(pub u32);

/// Wire namespace-pool index (0 == null).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NamespaceIx(pub u32);

/// Wire multiname-pool index (0 == null).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MultinameIx(pub u32);

/// `From`/`Into` helpers for each axis newtype.
macro_rules! axis_impl {
    ($t:ty) => {
        impl From<u32> for $t {
            fn from(v: u32) -> Self {
                Self(v)
            }
        }
        impl From<$t> for u32 {
            fn from(v: $t) -> Self {
                v.0
            }
        }
    };
}

axis_impl!(MethodIx);
axis_impl!(ClassIx);
axis_impl!(StringIx);
axis_impl!(NamespaceIx);
axis_impl!(MultinameIx);

/// Canonical shift: `new = old - #{deleted below old}` with the
/// `ff_gt`/garbage (`>= 2^31`) pass-through.
#[must_use]
pub(crate) fn shift_u32(deleted_sorted: &[usize], old: u32) -> u32 {
    if cast::wrap_i32(old) < 0 {
        return old;
    }
    let below = cast::to_u32(
        deleted_sorted
            .iter()
            .take_while(|&&d| cast::to_u32(d) < old)
            .count(),
    );
    old - below
}

/// Single remap view over every index axis.
#[derive(Clone, Copy, Debug)]
pub enum Remap<'a> {
    /// Sorted deleted indices (delete compaction).
    Shift(&'a [usize]),
    /// Fresh-wire to app-wire map (merge permutation or pool map).
    Map(&'a HashMap<u32, u32>),
}

impl<'a> Remap<'a> {
    /// Shift table from sorted deleted indices.
    #[must_use]
    pub fn shift(deleted: &'a [usize]) -> Self {
        Self::Shift(deleted)
    }

    /// Hash permutation (class reorder).
    #[must_use]
    pub fn permutation(map: &'a HashMap<u32, u32>) -> Self {
        Self::Map(map)
    }

    /// PoolDomain map (fresh-wire to app-wire).
    #[must_use]
    pub fn pool(map: &'a HashMap<u32, u32>) -> Self {
        Self::Map(map)
    }

    /// Remap one method index (`None` = missing pool entry).
    #[must_use]
    pub fn apply_method(&self, old: MethodIx) -> Option<MethodIx> {
        match self {
            Self::Shift(deleted) => Some(MethodIx::from(shift_u32(deleted, u32::from(old)))),
            Self::Map(map) => map.get(&u32::from(old)).copied().map(MethodIx::from),
        }
    }

    /// Remap one class index (`None` = unmapped permutation entry).
    #[must_use]
    pub fn apply_class(&self, old: ClassIx) -> Option<ClassIx> {
        match self {
            Self::Shift(deleted) => Some(ClassIx::from(shift_u32(deleted, u32::from(old)))),
            Self::Map(map) => map.get(&u32::from(old)).copied().map(ClassIx::from),
        }
    }

    /// Remap one string index (`None` = missing pool entry).
    #[must_use]
    pub fn apply_string(&self, old: StringIx) -> Option<StringIx> {
        match self {
            Self::Shift(deleted) => Some(StringIx::from(shift_u32(deleted, u32::from(old)))),
            Self::Map(map) => map.get(&u32::from(old)).copied().map(StringIx::from),
        }
    }

    /// Remap one namespace index (`None` = missing pool entry).
    #[must_use]
    pub fn apply_namespace(&self, old: NamespaceIx) -> Option<NamespaceIx> {
        match self {
            Self::Shift(deleted) => Some(NamespaceIx::from(shift_u32(deleted, u32::from(old)))),
            Self::Map(map) => map.get(&u32::from(old)).copied().map(NamespaceIx::from),
        }
    }

    /// Remap one multiname index (`None` = missing pool entry).
    #[must_use]
    pub fn apply_multiname(&self, old: MultinameIx) -> Option<MultinameIx> {
        match self {
            Self::Shift(deleted) => Some(MultinameIx::from(shift_u32(deleted, u32::from(old)))),
            Self::Map(map) => map.get(&u32::from(old)).copied().map(MultinameIx::from),
        }
    }

    /// Class permutation pairs for table reorder backup.
    #[must_use]
    pub fn class_pairs(&self) -> Vec<(ClassIx, ClassIx)> {
        match self {
            Self::Shift(_) => Vec::new(),
            Self::Map(map) => map
                .iter()
                .map(|(&f, &t)| (ClassIx::from(f), ClassIx::from(t)))
                .collect(),
        }
    }
}
