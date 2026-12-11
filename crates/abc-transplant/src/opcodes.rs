// SPDX-License-Identifier: LGPL-3.0-or-later
//! AVM2 opcode table, generated from FFDec `*Ins` declarations,
//! resolved against `AVM2Code` registration (conflicts go to the registered
//! class; drift between the two fails generation).
//! Each operand carries its width (for skipping) and its constant-pool
//! domain (for merge remapping; `Raw` = never remapped). `Method`/`Class`
//! are the delete+pack remap targets. `Unsupported` marks version-gated
//! numeric pools (decimal/float) unrepresentable on 46.16 — the walker
//! skips them by width; the merge valves on them. LookupSwitch (`Cases`)
//! has a count-driven tail handled by the walker.
//! Unregistered opcodes decode as zero-operand single bytes (FFDec
//! `UnknownInstruction` parity: `AVM2Code` fills every null slot with it
//! and parsing continues). This is what keeps real-world method bodies
//! fully walkable — mxmlc emits bare 0x00 bytes mid-method (e.g. in
//! `SystemManager` handlers) that a stop-at-unknown walker would leave
//! behind as an unmapped tail with stale pool refs and branch targets.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    U8,
    S8,
    S16,
    S24,
    U30,
    Cases,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pool {
    Raw,
    String,
    Int,
    UInt,
    Double,
    Namespace,
    Multiname,
    Method,
    Class,
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpDef {
    pub width: Width,
    pub pool: Pool,
}

use {
    Pool::{Class, Double, Int, Method, Multiname, Namespace, Raw, String, UInt, Unsupported},
    Width::{Cases, S16, S24, S8, U30, U8},
};

/// One operand descriptor; keeps each layout table below on one line.
const fn opdef(width: Width, pool: Pool) -> OpDef {
    OpDef { width, pool }
}

const BARE: &[OpDef] = &[];
const S16_RAW: &[OpDef] = &[opdef(S16, Raw)];
const S24_RAW: &[OpDef] = &[opdef(S24, Raw)];
const S24_RAW_THEN_CASES_RAW: &[OpDef] = &[opdef(S24, Raw), opdef(Cases, Raw)];
const S8_RAW: &[OpDef] = &[opdef(S8, Raw)];
const U30_CLASS: &[OpDef] = &[opdef(U30, Class)];
const U30_DOUBLE: &[OpDef] = &[opdef(U30, Double)];
const U30_INT: &[OpDef] = &[opdef(U30, Int)];
const U30_METHOD: &[OpDef] = &[opdef(U30, Method)];
const U30_METHOD_THEN_U30_RAW: &[OpDef] = &[opdef(U30, Method), opdef(U30, Raw)];
const U30_MULTINAME: &[OpDef] = &[opdef(U30, Multiname)];
const U30_MULTINAME_THEN_U30_RAW: &[OpDef] = &[opdef(U30, Multiname), opdef(U30, Raw)];
const U30_NAMESPACE: &[OpDef] = &[opdef(U30, Namespace)];
const U30_RAW: &[OpDef] = &[opdef(U30, Raw)];
const U30_RAW_THEN_U30_RAW: &[OpDef] = &[opdef(U30, Raw), opdef(U30, Raw)];
const U30_STRING: &[OpDef] = &[opdef(U30, String)];
const U30_UINT: &[OpDef] = &[opdef(U30, UInt)];
const U30_UNSUPPORTED: &[OpDef] = &[opdef(U30, Unsupported)];
const DEBUG: &[OpDef] = &[
    opdef(U8, Raw),
    opdef(U30, String),
    opdef(U8, Raw),
    opdef(U30, Raw),
];

/// Operand layout per opcode, indexed by opcode byte.
///
/// Unregistered opcodes hold the empty layout (single-byte instruction,
/// FFDec `UnknownInstruction` parity — the caller keeps walking). Opcode
/// 0x7a holds the pre-17 layout here; `operands_for` swaps in the 46.17+
/// `convert_m_p` operand.
static TABLE: [&[OpDef]; 256] = [
    BARE,                       // 0x00 unknown
    BARE,                       // 0x01 bkpt
    BARE,                       // 0x02 nop
    BARE,                       // 0x03 throw
    U30_MULTINAME,              // 0x04 getsuper
    U30_MULTINAME,              // 0x05 setsuper
    U30_STRING,                 // 0x06 dxns
    BARE,                       // 0x07 dxnslate
    U30_RAW,                    // 0x08 kill
    BARE,                       // 0x09 label
    BARE,                       // 0x0A lf32x4
    BARE,                       // 0x0B sf32x4
    S24_RAW,                    // 0x0C ifnlt
    S24_RAW,                    // 0x0D ifnle
    S24_RAW,                    // 0x0E ifngt
    S24_RAW,                    // 0x0F ifnge
    S24_RAW,                    // 0x10 jump
    S24_RAW,                    // 0x11 iftrue
    S24_RAW,                    // 0x12 iffalse
    S24_RAW,                    // 0x13 ifeq
    S24_RAW,                    // 0x14 ifne
    S24_RAW,                    // 0x15 iflt
    S24_RAW,                    // 0x16 ifle
    S24_RAW,                    // 0x17 ifgt
    S24_RAW,                    // 0x18 ifge
    S24_RAW,                    // 0x19 ifstricteq
    S24_RAW,                    // 0x1A ifstrictne
    S24_RAW_THEN_CASES_RAW,     // 0x1B lookupswitch
    BARE,                       // 0x1C pushwith
    BARE,                       // 0x1D popscope
    BARE,                       // 0x1E nextname
    BARE,                       // 0x1F hasnext
    BARE,                       // 0x20 pushnull
    BARE,                       // 0x21 pushundefined
    U30_UNSUPPORTED,            // 0x22 pushfloat
    BARE,                       // 0x23 nextvalue
    S8_RAW,                     // 0x24 pushbyte
    S16_RAW,                    // 0x25 pushshort
    BARE,                       // 0x26 pushtrue
    BARE,                       // 0x27 pushfalse
    BARE,                       // 0x28 pushnan
    BARE,                       // 0x29 pop
    BARE,                       // 0x2A dup
    BARE,                       // 0x2B swap
    U30_STRING,                 // 0x2C pushstring
    U30_INT,                    // 0x2D pushint
    U30_UINT,                   // 0x2E pushuint
    U30_DOUBLE,                 // 0x2F pushdouble
    BARE,                       // 0x30 pushscope
    U30_NAMESPACE,              // 0x31 pushnamespace
    U30_RAW_THEN_U30_RAW,       // 0x32 hasnext2
    U30_UNSUPPORTED,            // 0x33 pushdecimal
    BARE,                       // 0x34 pushdnan
    BARE,                       // 0x35 li8
    BARE,                       // 0x36 li16
    BARE,                       // 0x37 li32
    BARE,                       // 0x38 lf32
    BARE,                       // 0x39 lf64
    BARE,                       // 0x3A si8
    BARE,                       // 0x3B si16
    BARE,                       // 0x3C si32
    BARE,                       // 0x3D sf32
    BARE,                       // 0x3E sf64
    BARE,                       // 0x3F unknown
    U30_METHOD,                 // 0x40 newfunction
    U30_RAW,                    // 0x41 call
    U30_RAW,                    // 0x42 construct
    U30_RAW_THEN_U30_RAW,       // 0x43 callmethod
    U30_METHOD_THEN_U30_RAW,    // 0x44 callstatic
    U30_MULTINAME_THEN_U30_RAW, // 0x45 callsuper
    U30_MULTINAME_THEN_U30_RAW, // 0x46 callproperty
    BARE,                       // 0x47 returnvoid
    BARE,                       // 0x48 returnvalue
    U30_RAW,                    // 0x49 constructsuper
    U30_MULTINAME_THEN_U30_RAW, // 0x4A constructprop
    BARE,                       // 0x4B callsuperid
    U30_MULTINAME_THEN_U30_RAW, // 0x4C callproplex
    U30_CLASS,                  // 0x4D callinterface
    U30_MULTINAME_THEN_U30_RAW, // 0x4E callsupervoid
    U30_MULTINAME_THEN_U30_RAW, // 0x4F callpropvoid
    BARE,                       // 0x50 sxi1
    BARE,                       // 0x51 sxi8
    BARE,                       // 0x52 sxi16
    U30_RAW,                    // 0x53 applytype
    U30_UNSUPPORTED,            // 0x54 pushfloat4
    U30_RAW,                    // 0x55 newobject
    U30_RAW,                    // 0x56 newarray
    BARE,                       // 0x57 newactivation
    U30_CLASS,                  // 0x58 newclass
    U30_MULTINAME,              // 0x59 getdescendants
    U30_RAW,                    // 0x5A newcatch
    U30_MULTINAME,              // 0x5B deldescendants
    BARE,                       // 0x5C unknown
    U30_MULTINAME,              // 0x5D findpropstrict
    U30_MULTINAME,              // 0x5E findproperty
    U30_MULTINAME,              // 0x5F finddef
    U30_MULTINAME,              // 0x60 getlex
    U30_MULTINAME,              // 0x61 setproperty
    U30_RAW,                    // 0x62 getlocal
    U30_RAW,                    // 0x63 setlocal
    BARE,                       // 0x64 getglobalscope
    U30_RAW,                    // 0x65 getscopeobject
    U30_MULTINAME,              // 0x66 getproperty
    U30_RAW,                    // 0x67 getouterscope
    U30_MULTINAME,              // 0x68 initproperty
    BARE,                       // 0x69 setpropertylate
    U30_MULTINAME,              // 0x6A deleteproperty
    BARE,                       // 0x6B deletepropertylate
    U30_RAW,                    // 0x6C getslot
    U30_RAW,                    // 0x6D setslot
    U30_RAW,                    // 0x6E getglobalslot
    U30_RAW,                    // 0x6F setglobalslot
    BARE,                       // 0x70 convert_s
    BARE,                       // 0x71 esc_xelem
    BARE,                       // 0x72 esc_xattr
    BARE,                       // 0x73 convert_i
    BARE,                       // 0x74 convert_u
    BARE,                       // 0x75 convert_d
    BARE,                       // 0x76 convert_b
    BARE,                       // 0x77 convert_o
    BARE,                       // 0x78 checkfilter
    BARE,                       // 0x79 unknown
    BARE,                       // 0x7A convert_m_p
    BARE,                       // 0x7B unknown
    BARE,                       // 0x7C unknown
    BARE,                       // 0x7D unknown
    BARE,                       // 0x7E unknown
    BARE,                       // 0x7F unknown
    U30_MULTINAME,              // 0x80 coerce
    BARE,                       // 0x81 coerce_b
    BARE,                       // 0x82 coerce_a
    BARE,                       // 0x83 coerce_i
    BARE,                       // 0x84 coerce_d
    BARE,                       // 0x85 coerce_s
    U30_MULTINAME,              // 0x86 astype
    BARE,                       // 0x87 astypelate
    BARE,                       // 0x88 coerce_u
    BARE,                       // 0x89 coerce_o
    BARE,                       // 0x8A unknown
    BARE,                       // 0x8B unknown
    BARE,                       // 0x8C unknown
    BARE,                       // 0x8D unknown
    BARE,                       // 0x8E unknown
    U30_RAW,                    // 0x8F negate_p
    BARE,                       // 0x90 negate
    BARE,                       // 0x91 increment
    U30_RAW,                    // 0x92 inclocal
    BARE,                       // 0x93 decrement
    U30_RAW,                    // 0x94 declocal
    BARE,                       // 0x95 typeof
    BARE,                       // 0x96 not
    BARE,                       // 0x97 bitnot
    BARE,                       // 0x98 unknown
    BARE,                       // 0x99 unknown
    BARE,                       // 0x9A concat
    BARE,                       // 0x9B add_d
    U30_RAW,                    // 0x9C increment_p
    U30_RAW_THEN_U30_RAW,       // 0x9D inclocal_p
    U30_RAW,                    // 0x9E decrement_p
    U30_RAW_THEN_U30_RAW,       // 0x9F declocal_p
    BARE,                       // 0xA0 add
    BARE,                       // 0xA1 subtract
    BARE,                       // 0xA2 multiply
    BARE,                       // 0xA3 divide
    BARE,                       // 0xA4 modulo
    BARE,                       // 0xA5 lshift
    BARE,                       // 0xA6 rshift
    BARE,                       // 0xA7 urshift
    BARE,                       // 0xA8 bitand
    BARE,                       // 0xA9 bitor
    BARE,                       // 0xAA bitxor
    BARE,                       // 0xAB equals
    BARE,                       // 0xAC strictequals
    BARE,                       // 0xAD lessthan
    BARE,                       // 0xAE lessequals
    BARE,                       // 0xAF greaterthan
    BARE,                       // 0xB0 greaterequals
    BARE,                       // 0xB1 instanceof
    U30_MULTINAME,              // 0xB2 istype
    BARE,                       // 0xB3 istypelate
    BARE,                       // 0xB4 in
    U30_RAW,                    // 0xB5 add_p
    U30_RAW,                    // 0xB6 subtract_p
    U30_RAW,                    // 0xB7 multiply_p
    U30_RAW,                    // 0xB8 divide_p
    U30_RAW,                    // 0xB9 modulo_p
    BARE,                       // 0xBA unknown
    BARE,                       // 0xBB unknown
    BARE,                       // 0xBC unknown
    BARE,                       // 0xBD unknown
    BARE,                       // 0xBE unknown
    BARE,                       // 0xBF unknown
    BARE,                       // 0xC0 increment_i
    BARE,                       // 0xC1 decrement_i
    U30_RAW,                    // 0xC2 inclocal_i
    U30_RAW,                    // 0xC3 declocal_i
    BARE,                       // 0xC4 negate_i
    BARE,                       // 0xC5 add_i
    BARE,                       // 0xC6 subtract_i
    BARE,                       // 0xC7 multiply_i
    BARE,                       // 0xC8 unknown
    BARE,                       // 0xC9 unknown
    BARE,                       // 0xCA unknown
    BARE,                       // 0xCB unknown
    BARE,                       // 0xCC unknown
    BARE,                       // 0xCD unknown
    BARE,                       // 0xCE unknown
    BARE,                       // 0xCF unknown
    BARE,                       // 0xD0 getlocal0
    BARE,                       // 0xD1 getlocal1
    BARE,                       // 0xD2 getlocal2
    BARE,                       // 0xD3 getlocal3
    BARE,                       // 0xD4 setlocal0
    BARE,                       // 0xD5 setlocal1
    BARE,                       // 0xD6 setlocal2
    BARE,                       // 0xD7 setlocal3
    BARE,                       // 0xD8 unknown
    BARE,                       // 0xD9 unknown
    BARE,                       // 0xDA unknown
    BARE,                       // 0xDB unknown
    BARE,                       // 0xDC unknown
    BARE,                       // 0xDD unknown
    BARE,                       // 0xDE unknown
    BARE,                       // 0xDF unknown
    BARE,                       // 0xE0 unknown
    BARE,                       // 0xE1 unknown
    BARE,                       // 0xE2 unknown
    BARE,                       // 0xE3 unknown
    BARE,                       // 0xE4 unknown
    BARE,                       // 0xE5 unknown
    BARE,                       // 0xE6 unknown
    BARE,                       // 0xE7 unknown
    BARE,                       // 0xE8 unknown
    BARE,                       // 0xE9 unknown
    BARE,                       // 0xEA unknown
    BARE,                       // 0xEB unknown
    BARE,                       // 0xEC unknown
    BARE,                       // 0xED invalid
    BARE,                       // 0xEE abs_jump
    DEBUG,                      // 0xEF debug
    U30_RAW,                    // 0xF0 debugline
    U30_STRING,                 // 0xF1 debugfile
    U30_RAW,                    // 0xF2 bkptline
    BARE,                       // 0xF3 timestamp
    BARE,                       // 0xF4 unknown
    BARE,                       // 0xF5 verifypass
    BARE,                       // 0xF6 alloc
    BARE,                       // 0xF7 mark
    BARE,                       // 0xF8 wb
    BARE,                       // 0xF9 prologue
    BARE,                       // 0xFA sendenter
    BARE,                       // 0xFB doubletoatom
    BARE,                       // 0xFC sweep
    BARE,                       // 0xFD codegenop
    BARE,                       // 0xFE verifyop
    BARE,                       // 0xFF decode
];

/// Operand layout for `op` in an ABC of the given minor version.
/// Unregistered opcodes yield the empty layout (single-byte instruction,
/// FFDec `UnknownInstruction` parity — the caller keeps walking).
#[must_use]
pub fn operands_for(minor: u16, op: u8) -> &'static [OpDef] {
    // Version twin: only convert_m_p (0x7a on 46.17+) carries an operand;
    // every other twin decodes as a bare instruction. The decimal-pool
    // threshold is `abc`'s; `abc::op` has no convert_m_p constant yet,
    // so the opcode byte stays a literal here (see crate README).
    if minor >= abc::constant_pool::MINOR_WITH_DECIMAL && op == 0x7a {
        return U30_RAW; // convert_m_p
    }
    TABLE[usize::from(op)]
}

// 203 opcodes transcribed (+3 version twins), registration-checked.
