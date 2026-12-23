// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.exceptions.AVM2TypeErrorException`
//! (all message templates commented out upstream, so the
//! message is always `TypeError: Error #<code>`).

use super::avm2_execution_exception::Avm2ExecutionException;

/// AVM2 type error (Java `AVM2TypeErrorException`,
/// extends `AVM2ExecutionException`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}", .base.message)]
pub struct Avm2TypeErrorException {
    /// Base execution exception (Java superclass).
    pub base: Avm2ExecutionException,
    /// Error code (Java `code` parameter).
    pub code: i32,
}

impl Avm2TypeErrorException {
    /// Constructs with code and debug flag (Java
    /// two-argument constructor; `debug` has no effect
    /// upstream as all templates are commented out).
    #[must_use]
    pub fn new(code: i32, _debug: bool) -> Self {
        Self {
            base: Avm2ExecutionException::new(format!("TypeError: Error #{code}")),
            code,
        }
    }

    /// Constructs with code, debug flag, and params
    /// (Java three-argument constructor; params unused
    /// upstream).
    #[must_use]
    pub fn with_params(code: i32, debug: bool, _params: &[String]) -> Self {
        Self::new(code, debug)
    }
}
