//! Per-opcode AVM2 operand layout: width + pool domain per opcode
//! byte, minor-gated where the encoding changed. Opcode *numbers*
//! live in [`crate::op`]. Unregistered opcodes yield the empty
//! layout (bare single-byte instruction); strictness is the
//! caller's via [`is_representable`].

use crate::constant_pool::MINOR_WITH_DECIMAL;
use crate::op::{
    OP_CONVERT_M_P, OP_IFNLT, OP_IFSTRICTNE, OP_LOOKUPSWITCH, OP_PUSHDECIMAL, OP_PUSHFLOAT,
    OP_PUSHFLOAT4,
};

/// Encoded width of one operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    U8,    // one byte (pushbyte, debug kind/register)
    S8,    // one signed byte (pushbyte value)
    S16,   // pushshort: variable-length U30 on the wire, 16-bit value
    S24,   // 3-byte little-endian signed branch offset
    U30,   // variable-length unsigned (LEB128)
    Cases, // lookupswitch tail: U30 count + (count + 1) S24 offsets
}

/// Constant-pool domain an operand indexes (`Raw` = not a pool index).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoolDomain {
    Raw,          // plain value (local/slot/count/argc/...)
    String,       // string pool
    Int,          // int pool
    UInt,         // uint pool
    Double,       // double pool
    Namespace,    // namespace pool
    NamespaceSet, // namespace-set pool (no code operand today)
    Multiname,    // multiname pool
    Method,       // method table (0-based position)
    Class,        // class/instance table (0-based position)
    Metadata,     // metadata table (no code operand today)
    Unsupported,  // version-gated numeric pool (see `is_representable`)
}

/// One operand's encoded shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OperandDef {
    pub width: Width,
    pub domain: PoolDomain,
}

const fn op(width: Width, domain: PoolDomain) -> OperandDef {
    OperandDef { width, domain }
}

const BARE: &[OperandDef] = &[];
const S16_RAW: &[OperandDef] = &[op(Width::S16, PoolDomain::Raw)];
const S24_RAW: &[OperandDef] = &[op(Width::S24, PoolDomain::Raw)];
const S24_THEN_CASES: &[OperandDef] = &[
    op(Width::S24, PoolDomain::Raw),
    op(Width::Cases, PoolDomain::Raw),
];
const S8_RAW: &[OperandDef] = &[op(Width::S8, PoolDomain::Raw)];
const U30_CLASS: &[OperandDef] = &[op(Width::U30, PoolDomain::Class)];
const U30_DOUBLE: &[OperandDef] = &[op(Width::U30, PoolDomain::Double)];
const U30_INT: &[OperandDef] = &[op(Width::U30, PoolDomain::Int)];
const U30_METHOD: &[OperandDef] = &[op(Width::U30, PoolDomain::Method)];
const U30_METHOD_RAW: &[OperandDef] = &[
    op(Width::U30, PoolDomain::Method),
    op(Width::U30, PoolDomain::Raw),
];
const U30_MULTINAME: &[OperandDef] = &[op(Width::U30, PoolDomain::Multiname)];
const U30_MULTINAME_RAW: &[OperandDef] = &[
    op(Width::U30, PoolDomain::Multiname),
    op(Width::U30, PoolDomain::Raw),
];
const U30_NAMESPACE: &[OperandDef] = &[op(Width::U30, PoolDomain::Namespace)];
const U30_RAW: &[OperandDef] = &[op(Width::U30, PoolDomain::Raw)];
const U30_RAW_PAIR: &[OperandDef] = &[
    op(Width::U30, PoolDomain::Raw),
    op(Width::U30, PoolDomain::Raw),
];
const U30_STRING: &[OperandDef] = &[op(Width::U30, PoolDomain::String)];
const U30_UINT: &[OperandDef] = &[op(Width::U30, PoolDomain::UInt)];
const U30_UNSUPPORTED: &[OperandDef] = &[op(Width::U30, PoolDomain::Unsupported)];
/// `debug`: U8 kind, U30 string, U8 register, U30 extra.
const DEBUG_OPERANDS: &[OperandDef] = &[
    op(Width::U8, PoolDomain::Raw),
    op(Width::U30, PoolDomain::String),
    op(Width::U8, PoolDomain::Raw),
    op(Width::U30, PoolDomain::Raw),
];

/// Operand layout per opcode byte. Unregistered opcodes are bare;
/// `convert_m_p` (0x7a) is bare here and gains its operand in
/// [`operands_for`] on minor >= 17.
static TABLE: [&[OperandDef]; 256] = [
    BARE,              // 0x00 unknown
    BARE,              // 0x01 bkpt
    BARE,              // 0x02 nop
    BARE,              // 0x03 throw
    U30_MULTINAME,     // 0x04 getsuper
    U30_MULTINAME,     // 0x05 setsuper
    U30_STRING,        // 0x06 dxns
    BARE,              // 0x07 dxnslate
    U30_RAW,           // 0x08 kill
    BARE,              // 0x09 label
    BARE,              // 0x0a lf32x4
    BARE,              // 0x0b sf32x4
    S24_RAW,           // 0x0c ifnlt
    S24_RAW,           // 0x0d ifnle
    S24_RAW,           // 0x0e ifngt
    S24_RAW,           // 0x0f ifnge
    S24_RAW,           // 0x10 jump
    S24_RAW,           // 0x11 iftrue
    S24_RAW,           // 0x12 iffalse
    S24_RAW,           // 0x13 ifeq
    S24_RAW,           // 0x14 ifne
    S24_RAW,           // 0x15 iflt
    S24_RAW,           // 0x16 ifle
    S24_RAW,           // 0x17 ifgt
    S24_RAW,           // 0x18 ifge
    S24_RAW,           // 0x19 ifstricteq
    S24_RAW,           // 0x1a ifstrictne
    S24_THEN_CASES,    // 0x1b lookupswitch
    BARE,              // 0x1c pushwith
    BARE,              // 0x1d popscope
    BARE,              // 0x1e nextname
    BARE,              // 0x1f hasnext
    BARE,              // 0x20 pushnull
    BARE,              // 0x21 pushundefined
    U30_UNSUPPORTED,   // 0x22 pushfloat
    BARE,              // 0x23 nextvalue
    S8_RAW,            // 0x24 pushbyte
    S16_RAW,           // 0x25 pushshort
    BARE,              // 0x26 pushtrue
    BARE,              // 0x27 pushfalse
    BARE,              // 0x28 pushnan
    BARE,              // 0x29 pop
    BARE,              // 0x2a dup
    BARE,              // 0x2b swap
    U30_STRING,        // 0x2c pushstring
    U30_INT,           // 0x2d pushint
    U30_UINT,          // 0x2e pushuint
    U30_DOUBLE,        // 0x2f pushdouble
    BARE,              // 0x30 pushscope
    U30_NAMESPACE,     // 0x31 pushnamespace
    U30_RAW_PAIR,      // 0x32 hasnext2
    U30_UNSUPPORTED,   // 0x33 pushdecimal
    BARE,              // 0x34 pushdnan
    BARE,              // 0x35 li8
    BARE,              // 0x36 li16
    BARE,              // 0x37 li32
    BARE,              // 0x38 lf32
    BARE,              // 0x39 lf64
    BARE,              // 0x3a si8
    BARE,              // 0x3b si16
    BARE,              // 0x3c si32
    BARE,              // 0x3d sf32
    BARE,              // 0x3e sf64
    BARE,              // 0x3f unknown
    U30_METHOD,        // 0x40 newfunction
    U30_RAW,           // 0x41 call
    U30_RAW,           // 0x42 construct
    U30_RAW_PAIR,      // 0x43 callmethod
    U30_METHOD_RAW,    // 0x44 callstatic
    U30_MULTINAME_RAW, // 0x45 callsuper
    U30_MULTINAME_RAW, // 0x46 callproperty
    BARE,              // 0x47 returnvoid
    BARE,              // 0x48 returnvalue
    U30_RAW,           // 0x49 constructsuper
    U30_MULTINAME_RAW, // 0x4a constructprop
    BARE,              // 0x4b callsuperid
    U30_MULTINAME_RAW, // 0x4c callproplex
    U30_CLASS,         // 0x4d callinterface
    U30_MULTINAME_RAW, // 0x4e callsupervoid
    U30_MULTINAME_RAW, // 0x4f callpropvoid
    BARE,              // 0x50 sxi1
    BARE,              // 0x51 sxi8
    BARE,              // 0x52 sxi16
    U30_RAW,           // 0x53 applytype
    U30_UNSUPPORTED,   // 0x54 pushfloat4
    U30_RAW,           // 0x55 newobject
    U30_RAW,           // 0x56 newarray
    BARE,              // 0x57 newactivation
    U30_CLASS,         // 0x58 newclass
    U30_MULTINAME,     // 0x59 getdescendants
    U30_RAW,           // 0x5a newcatch
    U30_MULTINAME,     // 0x5b deldescendants
    BARE,              // 0x5c unknown
    U30_MULTINAME,     // 0x5d findpropstrict
    U30_MULTINAME,     // 0x5e findproperty
    U30_MULTINAME,     // 0x5f finddef
    U30_MULTINAME,     // 0x60 getlex
    U30_MULTINAME,     // 0x61 setproperty
    U30_RAW,           // 0x62 getlocal
    U30_RAW,           // 0x63 setlocal
    BARE,              // 0x64 getglobalscope
    U30_RAW,           // 0x65 getscopeobject
    U30_MULTINAME,     // 0x66 getproperty
    U30_RAW,           // 0x67 getouterscope
    U30_MULTINAME,     // 0x68 initproperty
    BARE,              // 0x69 setpropertylate
    U30_MULTINAME,     // 0x6a deleteproperty
    BARE,              // 0x6b deletepropertylate
    U30_RAW,           // 0x6c getslot
    U30_RAW,           // 0x6d setslot
    U30_RAW,           // 0x6e getglobalslot
    U30_RAW,           // 0x6f setglobalslot
    BARE,              // 0x70 convert_s
    BARE,              // 0x71 esc_xelem
    BARE,              // 0x72 esc_xattr
    BARE,              // 0x73 convert_i
    BARE,              // 0x74 convert_u
    BARE,              // 0x75 convert_d
    BARE,              // 0x76 convert_b
    BARE,              // 0x77 convert_o
    BARE,              // 0x78 checkfilter
    BARE,              // 0x79 unknown
    BARE,              // 0x7a convert_m_p
    BARE,              // 0x7b unknown
    BARE,              // 0x7c unknown
    BARE,              // 0x7d unknown
    BARE,              // 0x7e unknown
    BARE,              // 0x7f unknown
    U30_MULTINAME,     // 0x80 coerce
    BARE,              // 0x81 coerce_b
    BARE,              // 0x82 coerce_a
    BARE,              // 0x83 coerce_i
    BARE,              // 0x84 coerce_d
    BARE,              // 0x85 coerce_s
    U30_MULTINAME,     // 0x86 astype
    BARE,              // 0x87 astypelate
    BARE,              // 0x88 coerce_u
    BARE,              // 0x89 coerce_o
    BARE,              // 0x8a unknown
    BARE,              // 0x8b unknown
    BARE,              // 0x8c unknown
    BARE,              // 0x8d unknown
    BARE,              // 0x8e unknown
    U30_RAW,           // 0x8f negate_p
    BARE,              // 0x90 negate
    BARE,              // 0x91 increment
    U30_RAW,           // 0x92 inclocal
    BARE,              // 0x93 decrement
    U30_RAW,           // 0x94 declocal
    BARE,              // 0x95 typeof
    BARE,              // 0x96 not
    BARE,              // 0x97 bitnot
    BARE,              // 0x98 unknown
    BARE,              // 0x99 unknown
    BARE,              // 0x9a concat
    BARE,              // 0x9b add_d
    U30_RAW,           // 0x9c increment_p
    U30_RAW_PAIR,      // 0x9d inclocal_p
    U30_RAW,           // 0x9e decrement_p
    U30_RAW_PAIR,      // 0x9f declocal_p
    BARE,              // 0xa0 add
    BARE,              // 0xa1 subtract
    BARE,              // 0xa2 multiply
    BARE,              // 0xa3 divide
    BARE,              // 0xa4 modulo
    BARE,              // 0xa5 lshift
    BARE,              // 0xa6 rshift
    BARE,              // 0xa7 urshift
    BARE,              // 0xa8 bitand
    BARE,              // 0xa9 bitor
    BARE,              // 0xaa bitxor
    BARE,              // 0xab equals
    BARE,              // 0xac strictequals
    BARE,              // 0xad lessthan
    BARE,              // 0xae lessequals
    BARE,              // 0xaf greaterthan
    BARE,              // 0xb0 greaterequals
    BARE,              // 0xb1 instanceof
    U30_MULTINAME,     // 0xb2 istype
    BARE,              // 0xb3 istypelate
    BARE,              // 0xb4 in
    U30_RAW,           // 0xb5 add_p
    U30_RAW,           // 0xb6 subtract_p
    U30_RAW,           // 0xb7 multiply_p
    U30_RAW,           // 0xb8 divide_p
    U30_RAW,           // 0xb9 modulo_p
    BARE,              // 0xba unknown
    BARE,              // 0xbb unknown
    BARE,              // 0xbc unknown
    BARE,              // 0xbd unknown
    BARE,              // 0xbe unknown
    BARE,              // 0xbf unknown
    BARE,              // 0xc0 increment_i
    BARE,              // 0xc1 decrement_i
    U30_RAW,           // 0xc2 inclocal_i
    U30_RAW,           // 0xc3 declocal_i
    BARE,              // 0xc4 negate_i
    BARE,              // 0xc5 add_i
    BARE,              // 0xc6 subtract_i
    BARE,              // 0xc7 multiply_i
    BARE,              // 0xc8 unknown
    BARE,              // 0xc9 unknown
    BARE,              // 0xca unknown
    BARE,              // 0xcb unknown
    BARE,              // 0xcc unknown
    BARE,              // 0xcd unknown
    BARE,              // 0xce unknown
    BARE,              // 0xcf unknown
    BARE,              // 0xd0 getlocal0
    BARE,              // 0xd1 getlocal1
    BARE,              // 0xd2 getlocal2
    BARE,              // 0xd3 getlocal3
    BARE,              // 0xd4 setlocal0
    BARE,              // 0xd5 setlocal1
    BARE,              // 0xd6 setlocal2
    BARE,              // 0xd7 setlocal3
    BARE,              // 0xd8 unknown
    BARE,              // 0xd9 unknown
    BARE,              // 0xda unknown
    BARE,              // 0xdb unknown
    BARE,              // 0xdc unknown
    BARE,              // 0xdd unknown
    BARE,              // 0xde unknown
    BARE,              // 0xdf unknown
    BARE,              // 0xe0 unknown
    BARE,              // 0xe1 unknown
    BARE,              // 0xe2 unknown
    BARE,              // 0xe3 unknown
    BARE,              // 0xe4 unknown
    BARE,              // 0xe5 unknown
    BARE,              // 0xe6 unknown
    BARE,              // 0xe7 unknown
    BARE,              // 0xe8 unknown
    BARE,              // 0xe9 unknown
    BARE,              // 0xea unknown
    BARE,              // 0xeb unknown
    BARE,              // 0xec unknown
    BARE,              // 0xed invalid
    BARE,              // 0xee abs_jump
    DEBUG_OPERANDS,    // 0xef debug
    U30_RAW,           // 0xf0 debugline
    U30_STRING,        // 0xf1 debugfile
    U30_RAW,           // 0xf2 bkptline
    BARE,              // 0xf3 timestamp
    BARE,              // 0xf4 unknown
    BARE,              // 0xf5 verifypass
    BARE,              // 0xf6 alloc
    BARE,              // 0xf7 mark
    BARE,              // 0xf8 wb
    BARE,              // 0xf9 prologue
    BARE,              // 0xfa sendenter
    BARE,              // 0xfb doubletoatom
    BARE,              // 0xfc sweep
    BARE,              // 0xfd codegenop
    BARE,              // 0xfe verifyop
    BARE,              // 0xff decode
];

/// Operand layout for `op` in an ABC of the given `minor` version.
/// Unregistered opcodes yield the empty layout (bare instruction).
#[must_use]
pub fn operands_for(minor: u16, op: u8) -> &'static [OperandDef] {
    if op == OP_CONVERT_M_P {
        return if minor >= MINOR_WITH_DECIMAL {
            U30_RAW
        } else {
            BARE
        };
    }
    TABLE[usize::from(op)]
}

/// Whether `op` is a conditional/unconditional S24 branch
/// (`ifnlt`..=`ifstrictne`, `jump` included).
#[must_use]
pub fn is_branch(op: u8) -> bool {
    (OP_IFNLT..=OP_IFSTRICTNE).contains(&op)
}

/// Whether `op` is `lookupswitch` (S24 default + [`Width::Cases`] tail).
#[must_use]
pub fn is_lookupswitch(op: u8) -> bool {
    op == OP_LOOKUPSWITCH
}

/// Version-gated numeric-pool pushes (`pushfloat`/`pushdecimal`/
/// `pushfloat4`): domain [`PoolDomain::Unsupported`] at every minor
/// (no float pool here; 46.16 emission never carries a decimal
/// pool). Nonzero operands must be rejected by callers.
#[must_use]
pub fn is_version_gated_numeric(op: u8) -> bool {
    matches!(op, OP_PUSHFLOAT | OP_PUSHDECIMAL | OP_PUSHFLOAT4)
}

/// Whether every operand of `op` at `minor` is representable here
/// (no [`PoolDomain::Unsupported`] operand). The gated numeric
/// pushes are unrepresentable on 46.16 (minor 16) and must be
/// refused rather than skipped.
#[must_use]
pub fn is_representable(minor: u16, op: u8) -> bool {
    operands_for(minor, op)
        .iter()
        .all(|def| def.domain != PoolDomain::Unsupported)
}
