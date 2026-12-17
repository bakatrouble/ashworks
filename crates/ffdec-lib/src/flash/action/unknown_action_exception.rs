// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/UnknownActionException.java`:
//! raised for unknown opcodes (Java `RuntimeException`
//! with `opCode`).

/// Unknown action opcode (Java `UnknownActionException`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownActionException {
    /// Opcode (Java `opCode`).
    pub op_code: i32,
}

impl UnknownActionException {
    /// Constructs the exception (Java constructor).
    #[must_use]
    pub const fn new(op_code: i32) -> Self {
        Self { op_code }
    }
}

impl std::fmt::Display for UnknownActionException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Unknown opCode: 0x{:x}", self.op_code)
    }
}

impl std::error::Error for UnknownActionException {}
