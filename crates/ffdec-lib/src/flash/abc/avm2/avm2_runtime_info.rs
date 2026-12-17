// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.AVM2RuntimeInfo`.

use super::avm2_runtime::Avm2Runtime;

/// AVM2 runtime info (Java `AVM2RuntimeInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Avm2RuntimeInfo {
    /// AVM2 runtime (Java `runtime`).
    pub runtime: Avm2Runtime,
    /// AVM2 version (Java `version`).
    pub version: i32,
    /// Debug flag (Java `debug`).
    pub debug: bool,
}

impl Avm2RuntimeInfo {
    /// Constructs runtime info (Java constructor).
    #[must_use]
    pub fn new(runtime: Avm2Runtime, version: i32, debug: bool) -> Self {
        Self {
            runtime,
            version,
            debug,
        }
    }
}
