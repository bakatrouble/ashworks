// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.exceptions.AVM2RangeErrorException`
//! (extends `AVM2ExecutionException`; the port keeps
//! the message and converts at throw sites).

use std::fmt;

use super::avm2_execution_exception::Avm2ExecutionException;

/// Range error exception (Java
/// `AVM2RangeErrorException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Avm2RangeErrorException {
    /// Detail message (Java exception message).
    pub message: String,
}

impl Avm2RangeErrorException {
    /// Constructs with an error code (Java
    /// constructor).
    #[must_use]
    pub fn new(code: i32, debug: bool) -> Self {
        Self {
            message: code_to_message(code, debug, &[]),
        }
    }

    /// Constructs with an error code and parameters
    /// (Java constructor; parameters are unused by the
    /// upstream message builder -- its switch is empty).
    #[must_use]
    pub fn with_params(code: i32, debug: bool, _params: &[String]) -> Self {
        Self {
            message: code_to_message(code, debug, &[]),
        }
    }

    /// Converts to the base execution exception (Java
    /// inheritance).
    #[must_use]
    pub fn to_execution_exception(&self) -> Avm2ExecutionException {
        Avm2ExecutionException::new(self.message.clone())
    }
}

/// Java `codeToMessage` (upstream switch is empty, so
/// `msg` is always null and the debug suffix never
/// applies -- preserved as written).
#[must_use]
pub fn code_to_message(code: i32, debug: bool, _params: &[String]) -> String {
    let msg: Option<String> = None;
    let mut result = format!("RangeError: Error #{code}");
    if debug && let Some(msg) = &msg {
        use std::fmt::Write as _;
        let _ = write!(result, ": {msg}");
    }
    result
}

impl fmt::Display for Avm2RangeErrorException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for Avm2RangeErrorException {}
