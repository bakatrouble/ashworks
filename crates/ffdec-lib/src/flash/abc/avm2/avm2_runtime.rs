// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.abc.avm2.AVM2Runtime`:
//! runtime kind enum.

/// AVM2 runtime kind (Java `AVM2Runtime`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Avm2Runtime {
    /// Unknown (Java `UNKNOWN`).
    #[default]
    Unknown,
    /// Adobe Flash (Java `ADOBE_FLASH`).
    AdobeFlash,
}
