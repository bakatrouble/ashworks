// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.DeobfuscationListener`
//! (`DeobfuscationListener.java:24-30`): callback fired
//! per deobfuscated item by the trap-removal passes
//! (`ABC.removeTraps`/`removeDeadCode`).

/// Listener for deobfuscation events (Java
/// `DeobfuscationListener`).
pub trait DeobfuscationListener {
    /// Called when an item is deobfuscated (Java
    /// `itemDeobfuscated`).
    fn item_deobfuscated(&mut self);
}
