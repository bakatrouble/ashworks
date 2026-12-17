// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.base.PasswordTag`.
//! Implementations need the `MD5Crypt` port
//! (Protect/EnableDebugger2 tags); `ProtectTag`
//! does not implement it yet (documented there).

/// Password-bearing tag (Java `PasswordTag`
/// interface).
pub trait PasswordTag {
    /// Sets the password (Java `setPassword`).
    fn set_password(&mut self, password: &str);

    /// Checks the password (Java `hasPassword`).
    fn has_password(&self, password: &str) -> bool;
}
