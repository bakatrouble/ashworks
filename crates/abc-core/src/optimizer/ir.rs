//! Stage 1–2 optimizer IR: explicit method-body CFG decoded from the
//! existing ABC reader, plus the invariants passes will rely on.
//!
//! Contract (see `docs/workflow/optimizer-ir.md`): observable behavior
//! only, conservative, opt-in, and never emit partially transformed
//! invalid code. This stage has **no transformations**: decode→emit is
//! semantically identical (branch/exception offsets and header counts
//! are recomputed; pool/method indices are preserved verbatim).
//!
//! Decode widths come from the verifier's own tables
//! (`crate::verify::tables`, mirroring `macromedia.abc.Decoder`), so the
//! IR and the verifier cannot drift apart on operand shapes. Frame
//! facts (operand-stack and scope depths) reuse the verifier's
//! per-opcode effects (`crate::verify::stack::effect`).

use crate::verify::VerifyError;

use super::analysis::FrameFacts;

/// Why a method body cannot enter (or leave) the IR. Every failure is
/// a bounded error: malformed or unsupported input never panics and
/// never yields partially emitted bytes.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum IrError {
    /// Verifier decode rejected the code (unknown opcode / truncated).
    #[error("decode: {0}")]
    Decode(#[from] VerifyError),
    /// Opcode the IR refuses at this version (see `optimizer-ir.md`).
    #[error("unsupported opcode 0x{opcode:02x} at pc {pc}: {reason}")]
    UnsupportedOpcode {
        pc: usize,
        opcode: u8,
        reason: &'static str,
    },
    /// Branch/switch/exception position is not an instruction boundary
    /// (or is only legal on unreachable code).
    #[error("misaligned target {target} referenced at pc {pc}")]
    MisalignedTarget { pc: usize, target: i64 },
    /// Exception table entry is structurally invalid for the IR.
    #[error("exception {index}: {reason}")]
    InvalidException { index: usize, reason: &'static str },
    /// Empty code slice.
    #[error("empty method body")]
    EmptyBody,
    /// Frame analysis found stack/scope underflow or a fall-off.
    #[error("frame analysis: {0}")]
    Frame(String),
    /// A hand-built or transformed IR violates an invariant.
    #[error("invalid IR: {0}")]
    InvalidIr(String),
    /// Recomputed branch displacement does not fit `s24`.
    #[error("branch at instruction {instr} displacement {displacement} exceeds s24")]
    BranchOutOfRange { instr: u32, displacement: i64 },
    /// Whole-file decode/encode/verify failure.
    #[error("file: {0}")]
    File(String),
}

/// A branch target in IR coordinates (instruction index, not pc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetRef {
    /// Instruction at this index.
    Instr(u32),
    /// Just past the last instruction (legal only unreachable).
    EndOfCode,
    /// Original absolute pc outside the code (legal only unreachable;
    /// the emitter refuses to encode it).
    BeyondCode(i64),
}

impl TargetRef {
    #[must_use]
    pub fn instr_index(self) -> Option<u32> {
        match self {
            Self::Instr(i) => Some(i),
            Self::EndOfCode | Self::BeyondCode(_) => None,
        }
    }
}

/// A code position (exception range ends) in IR coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodePos {
    Instr(u32),
    EndOfCode,
}

impl CodePos {
    /// Position as an instruction index (`len` for `EndOfCode`).
    #[must_use]
    pub fn index(self, instr_count: usize) -> u32 {
        match self {
            Self::Instr(i) => i,
            Self::EndOfCode => u32::try_from(instr_count).unwrap_or(u32::MAX),
        }
    }
}

/// `lookupswitch` targets (default + cases, wire order preserved).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IrSwitch {
    pub default: TargetRef,
    pub cases: Vec<TargetRef>,
}

/// `debug` operands (type, name string index, slot, line).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IrDebug {
    pub kind: u8,
    pub name: u32,
    pub slot: u8,
    pub line: u32,
}

/// One IR instruction. `operands` holds the non-branch operands in
/// wire order (0, 1 or 2 entries by [`Form`]; `debug` carries none and
/// uses `debug` instead). Pool/method/class/register indices are
/// preserved verbatim from the input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IrInstr {
    pub op: u8,
    pub operands: Vec<u32>,
    pub branch: Option<TargetRef>,
    pub switch: Option<IrSwitch>,
    pub debug: Option<IrDebug>,
    /// Original pc (diagnostics only; emission recomputes offsets).
    pub orig_pc: usize,
}

impl IrInstr {
    /// First operand (0 when none).
    #[must_use]
    pub fn a(&self) -> u32 {
        self.operands.first().copied().unwrap_or(0)
    }

    /// Second operand (0 when none).
    #[must_use]
    pub fn b(&self) -> u32 {
        self.operands.get(1).copied().unwrap_or(0)
    }
}

/// Control-flow edge kind from a block's last instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeKind {
    Fallthrough,
    Branch,
    SwitchDefault,
    SwitchCase(u32),
}

/// One CFG edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub to_block: u32,
    pub kind: EdgeKind,
}

/// Operand-stack/scope depths at an instruction entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameState {
    pub stack_depth: u32,
    pub scope_depth: u32,
}

/// Per-block frame facts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlockFrame {
    pub entry: Option<FrameState>,
    pub peak_stack: u32,
    pub peak_scope: u32,
}

/// One basic block: a contiguous instruction range `[start, end)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BasicBlock {
    pub start: u32,
    pub end: u32,
    pub successors: Vec<Edge>,
    pub reachable: bool,
    pub frame: BlockFrame,
    /// Exception indices whose `[from, to)` range covers any
    /// instruction of this block.
    pub covering_exceptions: Vec<u32>,
}

/// One exception region in IR coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IrException {
    pub from: CodePos,
    pub to: CodePos,
    pub target: CodePos,
    pub type_name: u32,
    pub name: u32,
}

impl IrException {
    /// Handler instruction index (validation requires `Instr`).
    #[must_use]
    pub fn handler_instr(self) -> Option<u32> {
        match self.target {
            CodePos::Instr(i) => Some(i),
            CodePos::EndOfCode => None,
        }
    }
}

/// Decoded method-body IR.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IrMethod {
    /// Method-table index (preserved).
    pub method: u32,
    /// ABC minor version the body was decoded under.
    pub minor: u16,
    pub instrs: Vec<IrInstr>,
    pub blocks: Vec<BasicBlock>,
    pub exceptions: Vec<IrException>,
    /// Declared initial scope depth (preserved; entry fact).
    pub scope_depth: u32,
    /// Lower bound for recomputed `max_locals`: `1 + param_count`
    /// (register 0 is `this`). Supplied by the caller.
    pub local_floor: u32,
    /// Header receipts from the input (diagnostics; emission
    /// recomputes all three counts).
    pub declared_max_stack: u32,
    pub declared_max_locals: u32,
    pub declared_max_scope: u32,
    /// Per-instruction entry frames (`None` = unreachable).
    pub instr_frames: Vec<Option<FrameState>>,
    /// Peak depths from frame analysis at decode time.
    pub peaks: FrameFacts,
}

impl IrMethod {
    /// Block index containing instruction `instr`.
    #[must_use]
    pub fn block_of(&self, instr: u32) -> Option<u32> {
        let b = self
            .blocks
            .iter()
            .position(|blk| instr >= blk.start && instr < blk.end)?;
        u32::try_from(b).ok()
    }

    /// Semantic instruction-stream equality with `other` (ignores
    /// `orig_pc` and header receipts): the decode→emit→decode proof.
    #[must_use]
    pub fn same_instructions(&self, other: &Self) -> bool {
        self.instrs.len() == other.instrs.len()
            && self.exceptions == other.exceptions
            && self.scope_depth == other.scope_depth
            && self
                .instrs
                .iter()
                .zip(&other.instrs)
                .all(|(a, b)| instr_semantics(a) == instr_semantics(b))
    }
}

fn instr_semantics(
    i: &IrInstr,
) -> (
    u8,
    &[u32],
    Option<TargetRef>,
    Option<&IrSwitch>,
    Option<IrDebug>,
) {
    (i.op, &i.operands, i.branch, i.switch.as_ref(), i.debug)
}

pub use super::decode::decode_method_body;
