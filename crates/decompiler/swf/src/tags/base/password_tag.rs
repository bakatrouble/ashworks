// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.base.PasswordTag`.
//! Implemented by `ProtectTag`,
//! `EnableDebuggerTag` and `EnableDebugger2Tag`
//! (MD5Crypt, slice 6e-38) and
//! `EnableTelemetryTag` (SHA-256).

/// Password-bearing tag (Java `PasswordTag`
/// interface).
pub trait PasswordTag {
    /// Sets the password (Java `setPassword`).
    fn set_password(&mut self, password: &str);

    /// Checks the password (Java `hasPassword`).
    fn has_password(&self, password: &str) -> bool;
}
