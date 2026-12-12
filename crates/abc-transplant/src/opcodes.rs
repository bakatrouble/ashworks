// SPDX-License-Identifier: LGPL-3.0-or-later
//! Thin wrapper over the Apache `abc::operands` layout table.
//!
//! The per-opcode width/pool-domain table (including the
//! minor-17 `convert_m_p` twin and the version-gated numeric
//! pushes) is owned by the `abc` crate. What stays local is the
//! FFDec-specific decode tolerance built on it: `codec::decode`
//! treats the empty layout `operands_for` returns for unregistered
//! opcodes as a bare single-byte instruction and keeps walking
//! (FFDec `UnknownInstruction` parity), and preserves truncated
//! tails verbatim.

pub use abc::operands::OperandDef as OpDef;
pub use abc::operands::PoolDomain as Pool;
pub use abc::operands::Width;
pub use abc::operands::operands_for;
