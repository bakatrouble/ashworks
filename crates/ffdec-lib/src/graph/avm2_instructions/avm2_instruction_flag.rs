// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.AVM2InstructionFlag`.

/// Instruction flags (Java `AVM2InstructionFlag`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Avm2InstructionFlag {
    /// Undocumented instruction (Java `UNDOCUMENTED`).
    Undocumented,
    /// Stack handling unknown (Java `UNKNOWN_STACK`).
    UnknownStack,
    /// Requires ES4 numerics minor version (Java
    /// `ES4_NUMERICS_MINOR`).
    Es4NumericsMinor,
    /// Requires Float major version (Java `FLOAT_MAJOR`).
    FloatMajor,
    /// Requires Float4 support (Java `FLOAT4_SUPPORT`).
    Float4Support,
    /// Operands unknown (Java `UNKNOWN_OPERANDS`).
    UnknownOperands,
    /// Does not work in standard flash player (Java
    /// `NO_FLASH_PLAYER`).
    NoFlashPlayer,
    /// Deprecated instruction (Java `DEPRECATED`).
    Deprecated,
    /// Works with domain memory (Java `DOMAIN_MEMORY`).
    DomainMemory,
}
