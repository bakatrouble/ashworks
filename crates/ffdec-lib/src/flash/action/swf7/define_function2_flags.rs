// SPDX-License-Identifier: LGPL-3.0-or-later
//! Preload/suppress flag bits of
//! `ActionDefineFunction2` (split of `field.rs` for
//! the layout limit): the nine wire flags as a typed
//! bitfield.

/// Preload/suppress flag bits for
/// `ActionDefineFunction2::new` (the nine wire flags).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DefineFunction2Flags(u16);

impl DefineFunction2Flags {
    pub const PRELOAD_PARENT: Self = Self(1 << 0);
    pub const PRELOAD_ROOT: Self = Self(1 << 1);
    pub const SUPPRESS_SUPER: Self = Self(1 << 2);
    pub const PRELOAD_SUPER: Self = Self(1 << 3);
    pub const SUPPRESS_ARGUMENTS: Self = Self(1 << 4);
    pub const PRELOAD_ARGUMENTS: Self = Self(1 << 5);
    pub const SUPPRESS_THIS: Self = Self(1 << 6);
    pub const PRELOAD_THIS: Self = Self(1 << 7);
    pub const PRELOAD_GLOBAL: Self = Self(1 << 8);

    #[must_use]
    pub const fn bit(on: bool, flag: Self) -> Self {
        if on { flag } else { Self(0) }
    }

    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

impl std::ops::BitOr for DefineFunction2Flags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}
