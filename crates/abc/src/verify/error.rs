//! Verification failure type shared by the verifier passes.

/// Verification failure. `pc` is a code offset unless noted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VerifyError {
    /// The ABC bytes could not be decoded at all (`verify_abc` only).
    Decode(String),
    /// Body owner indexes past the method table.
    InvalidMethodIndex { method: u32, method_count: u32 },
    /// Undefined opcode byte at `pc`.
    UnknownOpcode { pc: usize, opcode: u8 },
    /// Instruction at `pc` runs past the end of the code.
    TruncatedOperand { pc: usize },
    /// Pool operand past the end of its pool.
    PoolIndexOutOfBounds {
        pc: usize,
        opcode: u8,
        kind: &'static str,
        index: u32,
        pool_len: u32,
    },
    /// Method-table operand past the end of the table.
    MethodIndexOutOfBounds {
        pc: usize,
        opcode: u8,
        index: u32,
        count: u32,
    },
    /// Class-table operand past the end of the table.
    ClassIndexOutOfBounds {
        pc: usize,
        opcode: u8,
        index: u32,
        count: u32,
    },
    /// Register operand at or past `max_registers`.
    LocalIndexOutOfBounds {
        pc: usize,
        opcode: u8,
        index: u32,
        max_registers: u32,
    },
    /// Branch target is not an instruction boundary inside the code.
    BranchTargetMisaligned { pc: usize, target: i64 },
    /// `lookupswitch` case displacements decrease.
    LookupSwitchUnsorted { pc: usize },
    /// Exception entry `index` has an invalid range or pool index.
    ExceptionRangeInvalid { index: usize, reason: &'static str },
    /// Exception `field` (`from`/`to`/`target`) is not on a boundary.
    ExceptionMisaligned {
        index: usize,
        field: &'static str,
        offset: u32,
    },
    /// Instruction needs `needed` stack slots, `have` were present.
    StackUnderflow {
        pc: usize,
        opcode: u8,
        needed: u32,
        have: u32,
    },
    /// Stack depth exceeded the declared `max_stack`.
    StackOverflow {
        pc: usize,
        opcode: u8,
        max_stack: u32,
    },
    /// `newcatch` operand past the body's exception table.
    ExceptionIndexOutOfBounds { pc: usize, index: u32, count: u32 },
    /// Type-operand (`coerce`/`astype`/`istype`) multiname is a
    /// runtime-name form, not a compile-time type.
    MultinameKindMismatch {
        pc: usize,
        opcode: u8,
        index: u32,
        kind: &'static str,
    },
    /// `popscope` at the body's initial scope depth.
    ScopeUnderflow { pc: usize, opcode: u8 },
    /// Scope depth exceeded the declared `max_scope` (plus slack).
    ScopeOverflow {
        pc: usize,
        opcode: u8,
        max_scope: u32,
        peak: u32,
    },
    /// `returnvoid`/`returnvalue` disagrees with the declared return type.
    ReturnTypeMismatch {
        pc: usize,
        opcode: u8,
        declared_void: bool,
    },
    /// Reachable control flow runs past the last instruction (at `pc`).
    FallsOffEnd { pc: usize },
}

impl std::fmt::Display for VerifyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Decode(msg) => write!(f, "decode: {msg}"),
            Self::InvalidMethodIndex {
                method,
                method_count,
            } => write!(f, "body method index {method} past {method_count} methods"),
            Self::UnknownOpcode { pc, opcode } => {
                write!(f, "unknown opcode?? {opcode} (0x{opcode:02x}) at {pc}")
            }
            Self::TruncatedOperand { pc } => write!(f, "truncated operand at {pc}"),
            Self::PoolIndexOutOfBounds {
                pc,
                opcode,
                kind,
                index,
                pool_len,
            } => write!(
                f,
                "{kind} index {index} out of bounds (len {pool_len}) for opcode 0x{opcode:02x} at {pc}"
            ),
            Self::MethodIndexOutOfBounds {
                pc,
                opcode,
                index,
                count,
            } => write!(
                f,
                "method index {index} out of bounds (count {count}) for opcode 0x{opcode:02x} at {pc}"
            ),
            Self::ClassIndexOutOfBounds {
                pc,
                opcode,
                index,
                count,
            } => write!(
                f,
                "class index {index} out of bounds (count {count}) for opcode 0x{opcode:02x} at {pc}"
            ),
            Self::LocalIndexOutOfBounds {
                pc,
                opcode,
                index,
                max_registers,
            } => write!(
                f,
                "local index {index} at/past max_registers {max_registers} for opcode 0x{opcode:02x} at {pc}"
            ),
            Self::BranchTargetMisaligned { pc, target } => {
                write!(f, "branch at {pc} targets non-boundary {target}")
            }
            Self::LookupSwitchUnsorted { pc } => {
                write!(f, "lookupswitch at {pc}: cases not sorted")
            }
            Self::ExceptionRangeInvalid { index, reason } => {
                write!(f, "exception {index}: {reason}")
            }
            Self::ExceptionMisaligned {
                index,
                field,
                offset,
            } => write!(f, "exception {index}: {field} {offset} not on a boundary"),
            Self::StackUnderflow {
                pc,
                opcode,
                needed,
                have,
            } => write!(
                f,
                "stack underflow at {pc}: opcode 0x{opcode:02x} needs {needed}, have {have}"
            ),
            Self::StackOverflow {
                pc,
                opcode,
                max_stack,
            } => write!(
                f,
                "stack overflow at {pc}: opcode 0x{opcode:02x} exceeds max_stack {max_stack}"
            ),
            _ => self.write_tail(f),
        }
    }
}

impl VerifyError {
    fn write_tail(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReturnTypeMismatch {
                pc,
                opcode,
                declared_void,
            } => {
                if *declared_void {
                    write!(
                        f,
                        "returnvalue in :void method at {pc} (opcode 0x{opcode:02x})"
                    )
                } else {
                    write!(
                        f,
                        "returnvoid in non-void method at {pc} (opcode 0x{opcode:02x})"
                    )
                }
            }
            Self::ExceptionIndexOutOfBounds { pc, index, count } => write!(
                f,
                "newcatch exception index {index} out of bounds (count {count}) at {pc}"
            ),
            Self::MultinameKindMismatch {
                pc,
                opcode,
                index,
                kind,
            } => write!(
                f,
                "{kind} multiname {index} is not a type operand for opcode 0x{opcode:02x} at {pc}"
            ),
            Self::ScopeUnderflow { pc, opcode } => write!(
                f,
                "scope underflow at {pc}: opcode 0x{opcode:02x} pops below initial scope depth"
            ),
            Self::ScopeOverflow {
                pc,
                opcode,
                max_scope,
                peak,
            } => write!(
                f,
                "scope overflow at {pc}: opcode 0x{opcode:02x} depth {peak} exceeds max_scope {max_scope}"
            ),
            Self::FallsOffEnd { pc } => write!(f, "control falls off end of body after {pc}"),
            _ => unreachable!("tail variants handled in Display::fmt"),
        }
    }
}

impl std::error::Error for VerifyError {}
