// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.exceptions.AVM2VerifyErrorException`
//! (Java `Object[] params` are held as rendered strings;
//! message templates ported verbatim).

use super::avm2_execution_exception::Avm2ExecutionException;

/// Illegal opcode error code (Java `ILLEGAL_OPCODE`).
pub const ILLEGAL_OPCODE: i32 = 1011;
/// Branch target invalid error code (Java
/// `BRANCH_TARGET_INVALID_INSTRUCTION`).
pub const BRANCH_TARGET_INVALID_INSTRUCTION: i32 = 1021;
/// Cpool index out of range error code (Java
/// `CPOOL_INDEX_OUT_OF_RANGE`).
pub const CPOOL_INDEX_OUT_OF_RANGE: i32 = 1032;

/// AVM2 verify error (Java `AVM2VerifyErrorException`,
/// extends `AVM2ExecutionException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Avm2VerifyErrorException {
    /// Base execution exception (Java superclass).
    pub base: Avm2ExecutionException,
    /// Error code (Java `code` parameter).
    pub code: i32,
}

impl Avm2VerifyErrorException {
    /// Constructs with code and debug flag (Java
    /// two-argument constructor).
    #[must_use]
    pub fn new(code: i32, debug: bool) -> Self {
        Self::with_params(code, debug, &[])
    }

    /// Constructs with code, debug flag, and params
    /// (Java three-argument constructor).
    #[must_use]
    pub fn with_params(code: i32, debug: bool, params: &[String]) -> Self {
        Self {
            base: Avm2ExecutionException::new(code_to_message(code, debug, params)),
            code,
        }
    }
}

impl std::fmt::Display for Avm2VerifyErrorException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.base.message)
    }
}

impl std::error::Error for Avm2VerifyErrorException {}

/// Java `codeToMessage`.
fn code_to_message(code: i32, debug: bool, params: &[String]) -> String {
    let param = |index: usize| params.get(index).map_or_else(String::new, Clone::clone);
    let msg: Option<String> = match code {
        ILLEGAL_OPCODE => Some(format!(
            "Method {} contained illegal opcode {} at offset {}.",
            param(0),
            param(1),
            param(2)
        )),
        1014 => Some("class could not be found".to_string()),
        BRANCH_TARGET_INVALID_INSTRUCTION => Some(
            "At least one branch target was not on a valid instruction in the method.".to_string(),
        ),
        1030 => Some("Stack depth is unbalanced".to_string()),
        CPOOL_INDEX_OUT_OF_RANGE => Some(format!(
            "Cpool index {} is out of range {}.",
            param(0),
            param(1)
        )),
        _ => None,
    };
    let mut result = format!("VerifyError: Error #{code}");
    if debug && let Some(msg) = msg {
        result.push_str(": ");
        result.push_str(&msg);
    }
    result
}
