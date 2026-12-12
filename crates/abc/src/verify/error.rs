//! Verification failure type shared by the verifier passes.

/// Verification failure. `pc` is a code offset unless noted.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum VerifyError {
    /// The ABC bytes could not be decoded at all (`verify_abc` only).
    #[error("decode: {0}")]
    Decode(String),
    /// Body owner indexes past the method table.
    #[error("body method index {method} past {method_count} methods")]
    InvalidMethodIndex { method: u32, method_count: u32 },
    /// Undefined opcode byte at `pc`.
    #[error("unknown opcode?? {opcode} (0x{opcode:02x}) at {pc}")]
    UnknownOpcode { pc: usize, opcode: u8 },
    /// Instruction at `pc` runs past the end of the code.
    #[error("truncated operand at {pc}")]
    TruncatedOperand { pc: usize },
    /// Pool operand past the end of its pool.
    #[error(
        "{kind} index {index} out of bounds (len {pool_len}) for opcode 0x{opcode:02x} at {pc}"
    )]
    PoolIndexOutOfBounds {
        pc: usize,
        opcode: u8,
        kind: &'static str,
        index: u32,
        pool_len: u32,
    },
    /// Method-table operand past the end of the table.
    #[error(
        "method index {index} out of bounds (count {count}) for opcode 0x{opcode:02x} at {pc}"
    )]
    MethodIndexOutOfBounds {
        pc: usize,
        opcode: u8,
        index: u32,
        count: u32,
    },
    /// Class-table operand past the end of the table.
    #[error("class index {index} out of bounds (count {count}) for opcode 0x{opcode:02x} at {pc}")]
    ClassIndexOutOfBounds {
        pc: usize,
        opcode: u8,
        index: u32,
        count: u32,
    },
    /// Register operand at or past `max_registers`.
    #[error(
        "local index {index} at/past max_registers {max_registers} for opcode 0x{opcode:02x} at {pc}"
    )]
    LocalIndexOutOfBounds {
        pc: usize,
        opcode: u8,
        index: u32,
        max_registers: u32,
    },
    /// Branch target is not an instruction boundary inside the code.
    #[error("branch at {pc} targets non-boundary {target}")]
    BranchTargetMisaligned { pc: usize, target: i64 },
    /// `lookupswitch` case displacements decrease.
    #[error("lookupswitch at {pc}: cases not sorted")]
    LookupSwitchUnsorted { pc: usize },
    /// Exception entry `index` has an invalid range or pool index.
    #[error("exception {index}: {reason}")]
    ExceptionRangeInvalid { index: usize, reason: &'static str },
    /// Exception `field` (`from`/`to`/`target`) is not on a boundary.
    #[error("exception {index}: {field} {offset} not on a boundary")]
    ExceptionMisaligned {
        index: usize,
        field: &'static str,
        offset: u32,
    },
    /// Instruction needs `needed` stack slots, `have` were present.
    #[error("stack underflow at {pc}: opcode 0x{opcode:02x} needs {needed}, have {have}")]
    StackUnderflow {
        pc: usize,
        opcode: u8,
        needed: u32,
        have: u32,
    },
    /// Stack depth exceeded the declared `max_stack`.
    #[error("stack overflow at {pc}: opcode 0x{opcode:02x} exceeds max_stack {max_stack}")]
    StackOverflow {
        pc: usize,
        opcode: u8,
        max_stack: u32,
    },
    /// `newcatch` operand past the body's exception table.
    #[error("newcatch exception index {index} out of bounds (count {count}) at {pc}")]
    ExceptionIndexOutOfBounds { pc: usize, index: u32, count: u32 },
    /// Type-operand (`coerce`/`astype`/`istype`) multiname is a
    /// runtime-name form, not a compile-time type.
    #[error("{kind} multiname {index} is not a type operand for opcode 0x{opcode:02x} at {pc}")]
    MultinameKindMismatch {
        pc: usize,
        opcode: u8,
        index: u32,
        kind: &'static str,
    },
    /// `popscope` at the body's initial scope depth.
    #[error("scope underflow at {pc}: opcode 0x{opcode:02x} pops below initial scope depth")]
    ScopeUnderflow { pc: usize, opcode: u8 },
    /// Scope depth exceeded the declared `max_scope` (plus slack).
    #[error(
        "scope overflow at {pc}: opcode 0x{opcode:02x} depth {peak} exceeds max_scope {max_scope}"
    )]
    ScopeOverflow {
        pc: usize,
        opcode: u8,
        max_scope: u32,
        peak: u32,
    },
    /// `returnvoid`/`returnvalue` disagrees with the declared return type.
    #[error(
        "{}",
        if *declared_void {
            format!("returnvalue in :void method at {pc} (opcode 0x{opcode:02x})")
        } else {
            format!("returnvoid in non-void method at {pc} (opcode 0x{opcode:02x})")
        }
    )]
    ReturnTypeMismatch {
        pc: usize,
        opcode: u8,
        declared_void: bool,
    },
    /// Reachable control flow runs past the last instruction (at `pc`).
    #[error("control falls off end of body after {pc}")]
    FallsOffEnd { pc: usize },
}
