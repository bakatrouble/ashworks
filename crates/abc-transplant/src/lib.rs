// SPDX-License-Identifier: LGPL-3.0-or-later
//! abc-transplant library: ABC surgery for fast ActionScript round-trips.
//!
//! LGPL-3.0-or-later crate (FFDec-derived port; see the crate `LICENSE`
//! and the workspace `NOTICE`). It depends on this workspace's Apache-2.0
//! crates — `abc` for opcode/pool-kind constants, `swf-inspect`
//! for the symbolic dump (see `dump`), and `flex-swf` for the
//! borrowed raw-tag container passthrough (`flex_swf::raw`) —
//! never the other way around. The genuinely new FFDec-derived
//! logic lives here: the operand-layout table and codec, script
//! deletion/compaction, the transplant merge+remap, the
//! verifier-lite, and the DoABC2 payload rebuild (see `doabc`).
pub mod axis;
pub mod bits;
pub mod cast;
pub mod codec;
pub mod delete;
pub mod doabc;
pub mod dump;
pub mod merge;
pub mod opcodes;
pub mod plan;
pub mod spec;
pub mod verify;
pub mod walk;
