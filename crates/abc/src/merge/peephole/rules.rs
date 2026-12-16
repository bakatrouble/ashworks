//! Rewrite rules: the `OP_*` bodies of `macromedia.abc.Encoder` that inspect
//! the emitted window (`opat`) and then rewind, rewrite or drop instructions.
//!
//! Rules the reference has commented out are not ported: `returnvoid` after
//! `pushscope`, `jump` after `jump`, and the dead-code scan in `returnvalue`.

use crate::op;

use super::{Cur, Emitted, Peep, raw_u30, u30_bytes};

/// Coercions and conversions that are redundant after the listed opcodes.
const CONVERT_B_AFTER: [u8; 15] = [
    op::OP_EQUALS,
    op::OP_STRICTEQUALS,
    op::OP_NOT,
    op::OP_GREATERTHAN,
    op::OP_LESSTHAN,
    op::OP_GREATEREQUALS,
    op::OP_LESSEQUALS,
    op::OP_ISTYPE,
    op::OP_ISTYPELATE,
    op::OP_INSTANCEOF,
    op::OP_DELETEPROPERTY,
    op::OP_IN,
    op::OP_CONVERT_B,
    op::OP_PUSHTRUE,
    op::OP_PUSHFALSE,
];
const CONVERT_I_AFTER: [u8; 15] = [
    op::OP_CONVERT_I,
    op::OP_COERCE_I,
    op::OP_BITAND,
    op::OP_BITOR,
    op::OP_BITXOR,
    op::OP_LSHIFT,
    op::OP_RSHIFT,
    op::OP_ADD_I,
    op::OP_SUBTRACT_I,
    op::OP_INCREMENT_I,
    op::OP_DECREMENT_I,
    op::OP_MULTIPLY_I,
    op::OP_PUSHBYTE,
    op::OP_PUSHSHORT,
    op::OP_PUSHINT,
];
const COERCE_I_AFTER: [u8; 16] = [
    op::OP_COERCE_I,
    op::OP_CONVERT_I,
    op::OP_INCREMENT_I,
    op::OP_DECREMENT_I,
    op::OP_PUSHBYTE,
    op::OP_PUSHSHORT,
    op::OP_PUSHINT,
    op::OP_BITAND,
    op::OP_BITOR,
    op::OP_BITXOR,
    op::OP_LSHIFT,
    op::OP_RSHIFT,
    op::OP_ADD_I,
    op::OP_SUBTRACT_I,
    op::OP_MULTIPLY_I,
    op::OP_BITNOT,
];
const COERCE_U_AFTER: [u8; 3] = [op::OP_COERCE_U, op::OP_CONVERT_U, op::OP_URSHIFT];
const COERCE_D_AFTER: [u8; 10] = [
    op::OP_SUBTRACT,
    op::OP_MULTIPLY,
    op::OP_DIVIDE,
    op::OP_MODULO,
    op::OP_INCREMENT,
    op::OP_DECREMENT,
    op::OP_INCLOCAL,
    op::OP_DECLOCAL,
    op::OP_COERCE_D,
    op::OP_CONVERT_D,
];

/// Visit one decoded instruction (the reference's `OP_*` call).
pub(crate) fn visit(peep: &mut Peep, cur: &Cur<'_>) {
    dispatch(peep, cur.instr.opcode, cur);
}

/// Emit the instruction unchanged (peephole off).
pub(crate) fn plain(peep: &mut Peep, cur: &Cur<'_>) {
    plain_as(peep, cur.instr.opcode, cur);
}

fn dispatch(peep: &mut Peep, opcode: u8, cur: &Cur<'_>) {
    match opcode {
        op::OP_RETURNVALUE => returnvalue(peep, cur),
        op::OP_IFTRUE => iftrue(peep, cur),
        op::OP_IFFALSE => iffalse(peep, cur),
        op::OP_KILL => kill(peep, cur),
        op::OP_SETLOCAL => setlocal(peep, cur),
        op::OP_SETLOCAL1 => setlocal_fast(peep, cur, 1, op::OP_GETLOCAL1),
        op::OP_SETLOCAL2 => setlocal_fast(peep, cur, 2, op::OP_GETLOCAL2),
        op::OP_SETLOCAL3 => setlocal_fast(peep, cur, 3, op::OP_GETLOCAL3),
        op::OP_SUBTRACT => subtract(peep, cur, op::OP_DECREMENT),
        op::OP_SUBTRACT_I => subtract(peep, cur, op::OP_DECREMENT_I),
        op::OP_CONVERT_S => {
            drop_coerce_a(peep);
            string_result(peep, cur);
        }
        op::OP_COERCE_S => string_result(peep, cur),
        op::OP_CONVERT_B => skip_after(peep, cur, &CONVERT_B_AFTER),
        op::OP_CONVERT_I => skip_after(peep, cur, &CONVERT_I_AFTER),
        op::OP_COERCE_I => skip_after(peep, cur, &COERCE_I_AFTER),
        op::OP_COERCE_U => skip_after(peep, cur, &COERCE_U_AFTER),
        op::OP_COERCE_D => skip_after(peep, cur, &COERCE_D_AFTER),
        op::OP_COERCE => coerce(peep, cur),
        op::OP_PUSHBYTE => push_byte(peep, unsigned_byte_value(cur)),
        op::OP_PUSHSHORT => pushshort(peep, cur),
        op::OP_POP => pop(peep, cur),
        op::OP_NEWOBJECT => newobject(peep, cur),
        op::OP_GETPROPERTY => getproperty(peep, cur),
        op::OP_ADD
        | op::OP_SETPROPERTY
        | op::OP_INITPROPERTY
        | op::OP_SETGLOBALSLOT
        | op::OP_CALLPROPERTY => {
            drop_coerce_a(peep);
            plain_as(peep, opcode, cur);
        }
        _ => plain_as(peep, opcode, cur),
    }
}

fn plain_as(peep: &mut Peep, opcode: u8, cur: &Cur<'_>) {
    peep.begin(Emitted::new(
        opcode,
        cur.res.to_vec(),
        cur.instr.raw.clone(),
        cur.instr.orig_s24.clone(),
    ));
}

fn raw_op(peep: &mut Peep, opcode: u8, raw: Vec<u8>) {
    peep.begin(Emitted::new(opcode, Vec::new(), raw, Vec::new()));
}

/// `if (opat(1) == OP_coerce_a) rewind(1)`.
fn drop_coerce_a(peep: &mut Peep) {
    if peep.opat(1) == op::OP_COERCE_A {
        peep.rewind(1);
    }
}

/// First resolved operand value (merged pool index), `0` when absent.
fn res0(cur: &Cur<'_>) -> u32 {
    cur.res.first().map_or(0, |(_, value)| *value)
}

/// Unsigned value of a `pushbyte` operand (`Decoder`'s `readU8`).
fn unsigned_byte_value(cur: &Cur<'_>) -> i32 {
    cur.instr.raw.first().map_or(0, |b| i32::from(*b))
}

/// Emit unless the previous instruction already makes this one redundant.
fn skip_after(peep: &mut Peep, cur: &Cur<'_>, redundant_after: &[u8]) {
    if redundant_after.contains(&peep.opat(1)) {
        return;
    }
    plain_as(peep, cur.instr.opcode, cur);
}

fn returnvalue(peep: &mut Peep, cur: &Cur<'_>) {
    drop_coerce_a(peep);
    if peep.opat(1) == op::OP_PUSHUNDEFINED {
        peep.rewind(1);
        raw_op(peep, op::OP_RETURNVOID, Vec::new());
        return;
    }
    plain_as(peep, cur.instr.opcode, cur);
}

fn kill(peep: &mut Peep, cur: &Cur<'_>) {
    if matches!(peep.opat(1), op::OP_RETURNVALUE | op::OP_RETURNVOID) {
        return;
    }
    plain_as(peep, cur.instr.opcode, cur);
}

fn iftrue(peep: &mut Peep, cur: &Cur<'_>) {
    if peep.opat(1) == op::OP_CONVERT_B {
        peep.rewind(1);
    }
    if peep.opat(1) == op::OP_PUSHTRUE {
        peep.rewind(1);
        plain_as(peep, op::OP_JUMP, cur);
        return;
    }
    plain_as(peep, op::OP_IFTRUE, cur);
}

fn iffalse(peep: &mut Peep, cur: &Cur<'_>) {
    if peep.opat(1) == op::OP_CONVERT_B {
        peep.rewind(1);
    }
    if peep.opat(2) == op::OP_STRICTEQUALS && peep.opat(1) == op::OP_NOT {
        peep.rewind(2);
        plain_as(peep, op::OP_IFSTRICTEQ, cur);
        return;
    }
    if peep.opat(2) == op::OP_EQUALS && peep.opat(1) == op::OP_NOT {
        peep.rewind(2);
        plain_as(peep, op::OP_IFEQ, cur);
        return;
    }
    if peep.opat(1) == op::OP_NOT {
        peep.rewind(1);
        dispatch(peep, op::OP_IFTRUE, cur);
        return;
    }
    if peep.opat(1) == op::OP_PUSHFALSE {
        peep.rewind(1);
        plain_as(peep, op::OP_JUMP, cur);
        return;
    }
    plain_as(peep, op::OP_IFFALSE, cur);
}

fn setlocal(peep: &mut Peep, cur: &Cur<'_>) {
    let index = raw_u30(&cur.instr.raw);
    if inc_local(peep, index, op::OP_GETLOCAL) {
        return;
    }
    plain_as(peep, cur.instr.opcode, cur);
}

fn setlocal_fast(peep: &mut Peep, cur: &Cur<'_>, index: u32, get: u8) {
    if inc_local(peep, index, get) {
        return;
    }
    plain_as(peep, cur.instr.opcode, cur);
}

/// `getlocal n; increment(_i); setlocal n` → `inclocal(_i) n`. Returns
/// whether the rewrite fired.
fn inc_local(peep: &mut Peep, index: u32, get: u8) -> bool {
    let reads = peep.opat(2) == get && (get != op::OP_GETLOCAL || peep.int_at(2) == index);
    let opcode = match peep.opat(1) {
        op::OP_INCREMENT_I => op::OP_INCLOCAL_I,
        op::OP_INCREMENT => op::OP_INCLOCAL,
        _ => return false,
    };
    if !reads {
        return false;
    }
    peep.rewind(2);
    raw_op(peep, opcode, u30_bytes(index));
    true
}

/// `pushbyte 1; subtract` → `decrement` (`subtract_i` likewise).
fn subtract(peep: &mut Peep, cur: &Cur<'_>, decrement: u8) {
    if peep.opat(1) == op::OP_PUSHBYTE && peep.byte_at(1) == 1 {
        peep.rewind(1);
        raw_op(peep, decrement, Vec::new());
        return;
    }
    plain_as(peep, cur.instr.opcode, cur);
}

/// `convert_s` / `coerce_s`: nothing to do when the value is a string already.
fn string_result(peep: &mut Peep, cur: &Cur<'_>) {
    if matches!(
        peep.opat(1),
        op::OP_COERCE_S | op::OP_CONVERT_S | op::OP_PUSHSTRING | op::OP_TYPEOF
    ) {
        return;
    }
    if peep.opat(2) == op::OP_PUSHSTRING && peep.opat(1) == op::OP_ADD {
        return;
    }
    plain_as(peep, cur.instr.opcode, cur);
}

fn coerce(peep: &mut Peep, cur: &Cur<'_>) {
    if peep.opat(1) == op::OP_COERCE && peep.int_at(1) == res0(cur) {
        return;
    }
    plain_as(peep, cur.instr.opcode, cur);
}

/// `pushbyte n` (also reached from `pushshort`): a repeat of the same byte
/// becomes `dup`.
///
/// Java quirk mirrored: `Decoder` passes the operand **unsigned**
/// (`readU8`, 0..=255) for `OP_pushbyte` but `readByteAt` returns the
/// signed byte, so a repeated *negative* pushbyte (`255` vs `-1`) never
/// folds — only `pushshort`-originated calls (signed, −128..=127) can
/// fold negatives. The dispatch below therefore passes the raw unsigned
/// byte; the comparison stays against the signed window byte.
fn push_byte(peep: &mut Peep, n: i32) {
    let repeat = (peep.opat(1) == op::OP_PUSHBYTE && peep.byte_at(1) == n)
        || (peep.opat(1) == op::OP_DUP && peep.opat(2) == op::OP_PUSHBYTE && peep.byte_at(2) == n);
    if repeat {
        raw_op(peep, op::OP_DUP, Vec::new());
        return;
    }
    raw_op(peep, op::OP_PUSHBYTE, vec![n as u8]);
}

/// `pushshort n` with `n` in `-128..=127` becomes `pushbyte n`.
fn pushshort(peep: &mut Peep, cur: &Cur<'_>) {
    let n = raw_u30(&cur.instr.raw) as i32;
    if (-128..=127).contains(&n) {
        push_byte(peep, n);
        return;
    }
    plain_as(peep, cur.instr.opcode, cur);
}

/// `callproperty; pop` → `callpropvoid`; `callsuper; pop` → `callsupervoid`.
fn pop(peep: &mut Peep, cur: &Cur<'_>) {
    match peep.opat(1) {
        op::OP_CALLPROPERTY => peep.set_opcode_at(1, op::OP_CALLPROPVOID),
        op::OP_CALLSUPER => peep.set_opcode_at(1, op::OP_CALLSUPERVOID),
        _ => plain_as(peep, cur.instr.opcode, cur),
    }
}

fn newobject(peep: &mut Peep, cur: &Cur<'_>) {
    if peep.opat(1) == op::OP_COERCE_A && raw_u30(&cur.instr.raw) >= 1 {
        peep.rewind(1);
    }
    plain_as(peep, cur.instr.opcode, cur);
}

/// `findpropstrict X; getproperty X` → `getlex X`.
fn getproperty(peep: &mut Peep, cur: &Cur<'_>) {
    if peep.opat(1) == op::OP_FINDPROPSTRICT && peep.int_at(1) == res0(cur) {
        peep.rewind(1);
        plain_as(peep, op::OP_GETLEX, cur);
        return;
    }
    plain_as(peep, cur.instr.opcode, cur);
}
