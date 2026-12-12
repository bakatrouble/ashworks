//! Opcode metadata: operand shapes, pool kinds and control flow.
//!
//! Operand widths follow the reference decoder's opcode walk
//! (`macromedia.abc.Decoder.Opcodes.decode` in the Flex 4.16.1 sources),
//! cross-checked against the `swf` 0.5 `OpCode` enumeration. This table is
//! written for this crate; no code is taken from any other port.

/// Which constant pool an operand indexes (for bounds checks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PoolKind {
    Int,
    Uint,
    Double,
    Decimal,
    Str,
    Namespace,
    Multiname,
}

impl PoolKind {
    #[must_use]
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Int => "int",
            Self::Uint => "uint",
            Self::Double => "double",
            Self::Decimal => "decimal",
            Self::Str => "string",
            Self::Namespace => "namespace",
            Self::Multiname => "multiname",
        }
    }
}

/// Operand wire shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    None,
    /// One immediate byte (`pushbyte`, `getscopeobject`, `getouterscope`).
    U8,
    /// One `u30`.
    U30,
    /// Two `u30`s (call-style `index, argc`, `hasnext2` registers, …).
    U30x2,
    /// One signed 24-bit branch displacement.
    S24,
    /// `lookupswitch`: `s24` default, `u30` count, `count + 1` × `s24`.
    LookupSwitch,
    /// `debug`: type `u8`, pool index `u30`, slot `u8`, line `u30`.
    Debug,
}

/// Control-flow shape of an instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Flow {
    /// Falls through to the next instruction.
    Fall,
    /// Unconditional branch only (no fallthrough).
    Jump,
    /// Branch plus fallthrough.
    Cond,
    /// `lookupswitch`: every case/default is a successor.
    Switch,
    /// `returnvoid` / `returnvalue`: terminates the path.
    Return,
    /// `throw`: terminates the path.
    Throw,
}

/// Non-pool table an operand indexes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IndexKind {
    None,
    Method,
    Class,
    /// Exception-table index (`newcatch` operand).
    Exception,
}

/// Operand metadata for one opcode.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spec {
    pub form: Form,
    pub flow: Flow,
    /// Pool kind of the first `u30` operand, when it indexes a pool.
    pub pool: Option<PoolKind>,
    /// Method/class table of the first `u30` operand, when applicable.
    pub index: IndexKind,
    /// First `u30` operand is a register index.
    pub local_a: bool,
    /// Second `u30` operand is a register index.
    pub local_b: bool,
}

const NONE: Spec = Spec {
    form: Form::None,
    flow: Flow::Fall,
    pool: None,
    index: IndexKind::None,
    local_a: false,
    local_b: false,
};

const fn u30(pool: Option<PoolKind>) -> Spec {
    Spec {
        form: Form::U30,
        flow: Flow::Fall,
        pool,
        index: IndexKind::None,
        local_a: false,
        local_b: false,
    }
}

const fn u30x2(pool: Option<PoolKind>) -> Spec {
    Spec {
        form: Form::U30x2,
        flow: Flow::Fall,
        pool,
        index: IndexKind::None,
        local_a: false,
        local_b: false,
    }
}

const fn s24(flow: Flow) -> Spec {
    Spec {
        form: Form::S24,
        flow,
        pool: None,
        index: IndexKind::None,
        local_a: false,
        local_b: false,
    }
}

const LOCAL: Spec = Spec {
    form: Form::U30,
    flow: Flow::Fall,
    pool: None,
    index: IndexKind::None,
    local_a: true,
    local_b: false,
};

/// Metadata for `op`, or `None` when the opcode is not defined.
#[must_use]
pub(crate) fn spec(op: u8) -> Option<Spec> {
    if op < 0x80 {
        spec_lo(op)
    } else {
        spec_hi(op)
    }
}

fn spec_lo(op: u8) -> Option<Spec> {
    Some(match op {
        0x01
        | 0x02
        | 0x07
        | 0x09
        | 0x1c..=0x1f
        | 0x20
        | 0x21
        | 0x23
        | 0x26..=0x2b
        | 0x30
        | 0x34..=0x3e
        | 0x50..=0x52
        | 0x57
        | 0x5b
        | 0x64
        | 0x70..=0x79 => NONE,
        0x03 => Spec {
            flow: Flow::Throw,
            ..NONE
        },
        0x5a => Spec {
            index: IndexKind::Exception,
            ..u30(None)
        }, // newcatch (exception-table index, not a multiname)
        0x04 | 0x05 | 0x59 | 0x5d..=0x61 | 0x66 | 0x68 | 0x6a => u30(Some(PoolKind::Multiname)),
        0x06 | 0x2c => u30(Some(PoolKind::Str)),
        0x08 | 0x22 | 0x62 | 0x63 => LOCAL,
        0x0c..=0x0f | 0x11 | 0x12 | 0x13..=0x1a => s24(Flow::Cond),
        0x10 => s24(Flow::Jump),
        0x1b => Spec {
            form: Form::LookupSwitch,
            flow: Flow::Switch,
            ..NONE
        },
        0x24 | 0x65 | 0x67 => Spec {
            form: Form::U8,
            ..NONE
        },
        0x25 | 0x41 | 0x42 | 0x49 | 0x53 | 0x55 | 0x56 | 0x6c..=0x6f | 0x7a => u30(None),
        0x2d => u30(Some(PoolKind::Int)),
        0x2e => u30(Some(PoolKind::Uint)),
        0x2f => u30(Some(PoolKind::Double)),
        0x31 => u30(Some(PoolKind::Namespace)),
        0x32 => Spec {
            local_a: true,
            local_b: true,
            ..u30x2(None)
        },
        0x33 => u30(Some(PoolKind::Decimal)),
        0x40 => Spec {
            index: IndexKind::Method,
            ..u30(None)
        },
        0x43 => u30x2(None),
        0x44 => Spec {
            index: IndexKind::Method,
            ..u30x2(None)
        },
        0x45 | 0x46 | 0x4a | 0x4c | 0x4e | 0x4f => u30x2(Some(PoolKind::Multiname)),
        0x47 | 0x48 => Spec {
            flow: Flow::Return,
            ..NONE
        },
        0x58 => Spec {
            index: IndexKind::Class,
            ..u30(None)
        },
        _ => return None,
    })
}

fn spec_hi(op: u8) -> Option<Spec> {
    Some(match op {
        0x80 | 0x86 | 0xb2 => u30(Some(PoolKind::Multiname)),
        0x81..=0x85
        | 0x87..=0x89
        | 0x90
        | 0x91
        | 0x93
        | 0x95..=0x97
        | 0xa0..=0xb1
        | 0xb3
        | 0xb4
        | 0xc0
        | 0xc1
        | 0xc4..=0xc7
        | 0xd0..=0xd7
        | 0xf3 => NONE,
        0x8f | 0x9c | 0x9e | 0xb5..=0xb9 | 0xf0 | 0xf2 => u30(None),
        0x92 | 0x94 | 0xc2 | 0xc3 => LOCAL,
        0x9d | 0x9f => Spec {
            local_b: true,
            ..u30x2(None)
        },
        0xef => Spec {
            form: Form::Debug,
            ..NONE
        },
        0xf1 => u30(Some(PoolKind::Str)),
        _ => return None,
    })
}
