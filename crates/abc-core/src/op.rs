//! AVM2 opcode numbers (`ActionBlockConstants`, single source of truth).
//!
//! Values match `swf::avm2::opcode::OpCode` (Ruffle `swf` 0.4), which is the
//! independent cross-check for everything the emitter produces.

pub const OP_NOP: u8 = 0x02;
pub const OP_THROW: u8 = 0x03;
pub const OP_GETSUPER: u8 = 0x04;
pub const OP_SETSUPER: u8 = 0x05;
pub const OP_DXNS: u8 = 0x06;
pub const OP_DXNSLATE: u8 = 0x07;
pub const OP_KILL: u8 = 0x08;
pub const OP_LABEL: u8 = 0x09;

pub const OP_IFNLT: u8 = 0x0c;
pub const OP_IFNLE: u8 = 0x0d;
pub const OP_IFNGT: u8 = 0x0e;
pub const OP_IFNGE: u8 = 0x0f;
pub const OP_JUMP: u8 = 0x10;
pub const OP_IFTRUE: u8 = 0x11;
pub const OP_IFFALSE: u8 = 0x12;
pub const OP_IFEQ: u8 = 0x13;
pub const OP_IFNE: u8 = 0x14;
pub const OP_IFLT: u8 = 0x15;
pub const OP_IFLE: u8 = 0x16;
pub const OP_IFGT: u8 = 0x17;
pub const OP_IFGE: u8 = 0x18;
pub const OP_IFSTRICTEQ: u8 = 0x19;
pub const OP_IFSTRICTNE: u8 = 0x1a;
pub const OP_LOOKUPSWITCH: u8 = 0x1b;

pub const OP_PUSHWITH: u8 = 0x1c;
pub const OP_POPSCOPE: u8 = 0x1d;
pub const OP_NEXTNAME: u8 = 0x1e;
pub const OP_HASNEXT: u8 = 0x1f;
pub const OP_HASNEXT2: u8 = 0x32;

pub const OP_PUSHNULL: u8 = 0x20;
pub const OP_PUSHUNDEFINED: u8 = 0x21;
/// Java: `OP_pushuninitialized` (FFDec/Ruffle name: pushfloat).
pub const OP_PUSHFLOAT: u8 = 0x22;
pub const OP_NEXTVALUE: u8 = 0x23;
pub const OP_PUSHBYTE: u8 = 0x24;
pub const OP_PUSHSHORT: u8 = 0x25;
pub const OP_PUSHTRUE: u8 = 0x26;
pub const OP_PUSHFALSE: u8 = 0x27;
pub const OP_PUSHNAN: u8 = 0x28;
pub const OP_POP: u8 = 0x29;
pub const OP_DUP: u8 = 0x2a;
pub const OP_SWAP: u8 = 0x2b;
pub const OP_PUSHSTRING: u8 = 0x2c;
pub const OP_PUSHINT: u8 = 0x2d;
pub const OP_PUSHUINT: u8 = 0x2e;
pub const OP_PUSHDOUBLE: u8 = 0x2f;
pub const OP_PUSHSCOPE: u8 = 0x30;
/// Java: `OP_pushnamespace`.
pub const OP_PUSHNAMESPACE: u8 = 0x31;
/// Java: `OP_pushdecimal`.
pub const OP_PUSHDECIMAL: u8 = 0x33;

pub const OP_NEWFUNCTION: u8 = 0x40;
pub const OP_CALL: u8 = 0x41;
pub const OP_CONSTRUCT: u8 = 0x42;
/// Java: `OP_callmethod`.
pub const OP_CALLMETHOD: u8 = 0x43;
/// Java: `OP_callstatic`.
pub const OP_CALLSTATIC: u8 = 0x44;
pub const OP_CALLSUPER: u8 = 0x45;
pub const OP_CALLPROPERTY: u8 = 0x46;
pub const OP_RETURNVOID: u8 = 0x47;
pub const OP_RETURNVALUE: u8 = 0x48;
pub const OP_CONSTRUCTSUPER: u8 = 0x49;
pub const OP_CONSTRUCTPROP: u8 = 0x4a;
pub const OP_CALLPROPLEX: u8 = 0x4c;
/// No Java constant (FFDec/Ruffle name: callinterface).
pub const OP_CALLINTERFACE: u8 = 0x4d;
pub const OP_CALLSUPERVOID: u8 = 0x4e;
pub const OP_CALLPROPVOID: u8 = 0x4f;
pub const OP_APPLYTYPE: u8 = 0x53;
/// No Java constant (FFDec/Ruffle name: pushfloat4).
pub const OP_PUSHFLOAT4: u8 = 0x54;

pub const OP_NEWOBJECT: u8 = 0x55;
pub const OP_NEWARRAY: u8 = 0x56;
pub const OP_NEWACTIVATION: u8 = 0x57;
pub const OP_NEWCLASS: u8 = 0x58;
pub const OP_NEWCATCH: u8 = 0x5a;
/// Java: `OP_deldescendants`.
pub const OP_DELDESCENDANTS: u8 = 0x5b;
pub const OP_GETDESCENDANTS: u8 = 0x59;

pub const OP_FINDPROPSTRICT: u8 = 0x5d;
pub const OP_FINDPROPERTY: u8 = 0x5e;
/// Java: `OP_finddef`.
pub const OP_FINDDEF: u8 = 0x5f;
pub const OP_GETLEX: u8 = 0x60;
pub const OP_SETPROPERTY: u8 = 0x61;
pub const OP_GETLOCAL: u8 = 0x62;
pub const OP_SETLOCAL: u8 = 0x63;
pub const OP_GETGLOBALSCOPE: u8 = 0x64;
pub const OP_GETSCOPEOBJECT: u8 = 0x65;
pub const OP_GETPROPERTY: u8 = 0x66;
/// No Java constant (FFDec/Ruffle name: getouterscope).
pub const OP_GETOUTERSCOPE: u8 = 0x67;
pub const OP_INITPROPERTY: u8 = 0x68;
pub const OP_DELETEPROPERTY: u8 = 0x6a;
pub const OP_GETSLOT: u8 = 0x6c;
pub const OP_SETSLOT: u8 = 0x6d;
pub const OP_GETGLOBALSLOT: u8 = 0x6e;
pub const OP_SETGLOBALSLOT: u8 = 0x6f;

pub const OP_CONVERT_S: u8 = 0x70;
pub const OP_ESC_XELEM: u8 = 0x71;
pub const OP_ESC_XATTR: u8 = 0x72;
pub const OP_CONVERT_I: u8 = 0x73;
pub const OP_CONVERT_U: u8 = 0x74;
pub const OP_CONVERT_D: u8 = 0x75;
pub const OP_CONVERT_B: u8 = 0x76;
pub const OP_CONVERT_O: u8 = 0x77;
pub const OP_CHECKFILTER: u8 = 0x78;
/// Java: `OP_convert_m_p` (operand only on minor >= 17; see `operands`).
pub const OP_CONVERT_M_P: u8 = 0x7a;
/// Java: `OP_coerce_o`.
pub const OP_COERCE_O: u8 = 0x89;
/// Java: `OP_negate_p`.
pub const OP_NEGATE_P: u8 = 0x8f;

pub const OP_COERCE: u8 = 0x80;
pub const OP_COERCE_B: u8 = 0x81;
pub const OP_COERCE_A: u8 = 0x82;
pub const OP_COERCE_I: u8 = 0x83;
pub const OP_COERCE_D: u8 = 0x84;
pub const OP_COERCE_S: u8 = 0x85;
pub const OP_COERCE_U: u8 = 0x88;
pub const OP_ASTYPE: u8 = 0x86;
pub const OP_ASTYPELATE: u8 = 0x87;

pub const OP_NEGATE: u8 = 0x90;
pub const OP_INCREMENT: u8 = 0x91;
pub const OP_INCLOCAL: u8 = 0x92;
pub const OP_DECREMENT: u8 = 0x93;
pub const OP_DECLOCAL: u8 = 0x94;
pub const OP_TYPEOF: u8 = 0x95;
pub const OP_NOT: u8 = 0x96;
pub const OP_BITNOT: u8 = 0x97;
/// Java: `OP_increment_p`.
pub const OP_INCREMENT_P: u8 = 0x9c;
/// Java: `OP_inclocal_p`.
pub const OP_INCLOCAL_P: u8 = 0x9d;
/// Java: `OP_decrement_p`.
pub const OP_DECREMENT_P: u8 = 0x9e;
/// Java: `OP_declocal_p`.
pub const OP_DECLOCAL_P: u8 = 0x9f;

pub const OP_ADD: u8 = 0xa0;
pub const OP_SUBTRACT: u8 = 0xa1;
pub const OP_MULTIPLY: u8 = 0xa2;
pub const OP_DIVIDE: u8 = 0xa3;
pub const OP_MODULO: u8 = 0xa4;
pub const OP_LSHIFT: u8 = 0xa5;
pub const OP_RSHIFT: u8 = 0xa6;
pub const OP_URSHIFT: u8 = 0xa7;
pub const OP_BITAND: u8 = 0xa8;
pub const OP_BITOR: u8 = 0xa9;
pub const OP_BITXOR: u8 = 0xaa;
pub const OP_EQUALS: u8 = 0xab;
pub const OP_STRICTEQUALS: u8 = 0xac;
pub const OP_LESSTHAN: u8 = 0xad;
pub const OP_LESSEQUALS: u8 = 0xae;
pub const OP_GREATERTHAN: u8 = 0xaf;
pub const OP_GREATEREQUALS: u8 = 0xb0;
pub const OP_INSTANCEOF: u8 = 0xb1;
pub const OP_ISTYPE: u8 = 0xb2;
pub const OP_ISTYPELATE: u8 = 0xb3;
pub const OP_IN: u8 = 0xb4;
/// Java: `OP_add_p`.
pub const OP_ADD_P: u8 = 0xb5;
/// Java: `OP_subtract_p`.
pub const OP_SUBTRACT_P: u8 = 0xb6;
/// Java: `OP_multiply_p`.
pub const OP_MULTIPLY_P: u8 = 0xb7;
/// Java: `OP_divide_p`.
pub const OP_DIVIDE_P: u8 = 0xb8;
/// Java: `OP_modulo_p`.
pub const OP_MODULO_P: u8 = 0xb9;

pub const OP_INCREMENT_I: u8 = 0xc0;
pub const OP_DECREMENT_I: u8 = 0xc1;
pub const OP_INCLOCAL_I: u8 = 0xc2;
pub const OP_DECLOCAL_I: u8 = 0xc3;
pub const OP_NEGATE_I: u8 = 0xc4;
pub const OP_ADD_I: u8 = 0xc5;
pub const OP_SUBTRACT_I: u8 = 0xc6;
pub const OP_MULTIPLY_I: u8 = 0xc7;

pub const OP_GETLOCAL0: u8 = 0xd0;
pub const OP_GETLOCAL1: u8 = 0xd1;
pub const OP_GETLOCAL2: u8 = 0xd2;
pub const OP_GETLOCAL3: u8 = 0xd3;
pub const OP_SETLOCAL0: u8 = 0xd4;
pub const OP_SETLOCAL1: u8 = 0xd5;
pub const OP_SETLOCAL2: u8 = 0xd6;
pub const OP_SETLOCAL3: u8 = 0xd7;

/// Java: `OP_debug` (u8, string, u8, u30).
pub const OP_DEBUG: u8 = 0xef;
/// Java: `OP_debugline`.
pub const OP_DEBUGLINE: u8 = 0xf0;
/// Java: `OP_debugfile`.
pub const OP_DEBUGFILE: u8 = 0xf1;
/// Java: `OP_bkptline`.
pub const OP_BKPTLINE: u8 = 0xf2;
