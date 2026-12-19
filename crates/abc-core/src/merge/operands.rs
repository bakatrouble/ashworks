//! Method-body code remapping: operand shapes and the intern-pass walker.

use super::MergeError;
use super::intern::Merger;

/// Operand shape of one opcode (numbers from `ActionBlockConstants`;
/// cross-checked against `swf::avm2::opcode::OpCode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operand {
    /// No operands.
    None,
    /// One opaque `u8` (`pushbyte`, `getscopeobject`).
    Byte,
    /// One opaque `u30` (locals, slots, counts, params).
    U30,
    /// Two opaque `u30`s (`hasnext2`, `inclocal_p`, `declocal_p`).
    U30Pair,
    /// `s24` branch offset, relative to the instruction end.
    Branch,
    /// `lookupswitch`: default + cases `s24`, relative to the opcode.
    Switch,
    /// `u30` string index (`pushstring`, `dxns`).
    Str,
    /// `u30` namespace index (`pushnamespace`).
    Ns,
    /// `u30` int/uint/double/decimal index.
    Int,
    Uint,
    Double,
    Decimal,
    /// `u30` multiname index.
    Mn,
    /// multiname + `u30` argc.
    MnArgc,
    /// method index (`newfunction`).
    Method,
    /// method index + `u30` argc (`callstatic`, `callmethod` — Java
    /// remaps both through `methodInfo.getIndex`).
    MethodArgc,
    /// class index (`newclass`, via `classInfo.getIndex`).
    Class,
    /// exception index (`newcatch` — per-body, no remap).
    ExIndex,
    /// `OP_debug`: `u8, u30 string, u8, u30` (dropped when `!debug`).
    Debug,
    /// `OP_debugline`: `u30` line (dropped when `!debug`).
    DebugLine,
    /// `OP_debugfile`: `u30` string index (dropped with its string when
    /// `!debug`, like `IndexHistory.disableDebuggingInfo` skipping the
    /// decode so the pool entry is never copied).
    DebugFile,
}

#[expect(
    clippy::match_same_arms,
    reason = "one arm per AVM2 opcode mirroring ActionBlockConstants; identical bodies across distinct opcodes are the table"
)]
pub(crate) fn operand_shape(opcode: u8) -> Result<Operand, MergeError> {
    use Operand as O;
    Ok(match opcode {
        0x01 | 0x02 | 0x03 | 0x07 | 0x09 => O::None, // bkpt nop throw dxnslate label
        0x04 | 0x05 => O::Mn,                        // getsuper setsuper
        0x06 => O::Str,                              // dxns
        0x08 => O::U30,                              // kill
        0x0c..=0x1a => O::Branch,                    // if* + jump
        0x1b => O::Switch,                           // lookupswitch
        0x1c..=0x1f => O::None,
        0x20..=0x23 => O::None,
        0x24 => O::Byte, // pushbyte
        0x25 => O::U30,  // pushshort
        0x26..=0x2b => O::None,
        0x2c => O::Str, // pushstring
        0x2d => O::Int,
        0x2e => O::Uint,
        0x2f => O::Double,
        0x30 => O::None,              // pushscope
        0x31 => O::Ns,                // pushnamespace
        0x32 => O::U30Pair,           // hasnext2
        0x33 => O::Decimal,           // pushdecimal
        0x34 => O::None,              // pushdnan
        0x35..=0x3e => O::None,       // alchemy li*/si*/sf*
        0x40 => O::Method,            // newfunction
        0x41 | 0x42 => O::U30,        // call construct
        0x43 | 0x44 => O::MethodArgc, // callmethod callstatic
        0x45 | 0x46 => O::MnArgc,     // callsuper callproperty
        0x47 | 0x48 => O::None,
        0x49 => O::U30,                         // constructsuper
        0x4a | 0x4c | 0x4e | 0x4f => O::MnArgc, // constructprop callproplex callsupervoid callpropvoid
        0x50..=0x52 => O::None,                 // sxi*
        0x53 => O::U30,                         // applytype
        0x55 | 0x56 => O::U30,                  // newobject newarray
        0x57 => O::None,                        // newactivation
        0x58 => O::Class,                       // newclass
        0x59 => O::Mn,                          // getdescendants
        0x5a => O::ExIndex,                     // newcatch
        0x5b => O::None,                        // deldescendants
        0x5d..=0x60 => O::Mn,                   // findpropstrict findproperty finddef getlex
        0x61 => O::Mn,                          // setproperty
        0x62..=0x63 => O::U30,                  // getlocal setlocal
        0x64 => O::None,                        // getglobalscope
        0x65 => O::Byte,                        // getscopeobject
        0x66 => O::Mn,                          // getproperty
        // 0x67: absent from `ActionBlockConstants` (Ruffle reads
        // `GetOuterScope` + u30 there); passthrough keeps both happy.
        0x67 => O::U30,
        0x68 => O::Mn,         // initproperty
        0x6a => O::Mn,         // deleteproperty
        0x6c..=0x6f => O::U30, // get/set(slot|globalslot)
        0x70..=0x79 => O::None,
        0x7a => O::U30, // convert_m_p (decimal param, opaque)
        0x80 => O::Mn,  // coerce
        0x81..=0x85 => O::None,
        0x86 => O::Mn, // astype
        0x87..=0x89 => O::None,
        0x8f => O::U30,        // negate_p
        0x92 | 0x94 => O::U30, // inclocal declocal (local index)
        0x90..=0x97 => O::None,
        0x9c => O::U30,     // increment_p
        0x9d => O::U30Pair, // inclocal_p
        0x9e => O::U30,     // decrement_p
        0x9f => O::U30Pair, // declocal_p
        0xa0..=0xaf => O::None,
        0xb0 | 0xb1 => O::None,
        0xb2 => O::Mn, // istype
        0xb3 | 0xb4 => O::None,
        0xb5..=0xb9 => O::U30,  // arithmetic _p
        0xc0..=0xc7 => O::None, // _i variants
        0xd0..=0xd7 => O::None,
        0xef => O::Debug,
        0xf0 => O::DebugLine,
        0xf1 => O::DebugFile,
        0xf2 => O::U30,  // bkptline
        0xf3 => O::None, // timestamp
        other => return Err(MergeError::UnknownOpcode(other)),
    })
}

pub(crate) fn read_u30_at(code: &[u8], pos: &mut usize) -> Result<u32, MergeError> {
    let mut result: u32 = u32::from(*code.get(*pos).ok_or(MergeError::TruncatedCode)?);
    *pos += 1;
    if result & 0x80 == 0 {
        return Ok(result);
    }
    result = (result & 0x7f) | (u32::from(*code.get(*pos).ok_or(MergeError::TruncatedCode)?) << 7);
    *pos += 1;
    if result & 0x4000 == 0 {
        return Ok(result);
    }
    result =
        (result & 0x3fff) | (u32::from(*code.get(*pos).ok_or(MergeError::TruncatedCode)?) << 14);
    *pos += 1;
    if result & 0x20_0000 == 0 {
        return Ok(result);
    }
    result =
        (result & 0x1f_ffff) | (u32::from(*code.get(*pos).ok_or(MergeError::TruncatedCode)?) << 21);
    *pos += 1;
    if result & 0x1000_0000 == 0 {
        return Ok(result);
    }
    let fifth = u32::from(*code.get(*pos).ok_or(MergeError::TruncatedCode)?);
    *pos += 1;
    Ok((result & 0x0fff_ffff) | fifth.wrapping_shl(28))
}

pub(crate) fn read_s24_at(code: &[u8], pos: &mut usize) -> Result<i32, MergeError> {
    let b = code.get(*pos..*pos + 3).ok_or(MergeError::TruncatedCode)?;
    *pos += 3;
    let raw = u32::from(b[0]) | (u32::from(b[1]) << 8) | (u32::from(b[2]) << 16);
    Ok(raw.wrapping_shl(8).cast_signed() >> 8)
}

pub(crate) fn write_s24(out: &mut Vec<u8>, v: i32) {
    let raw = v.cast_unsigned() & 0xff_ffff;
    out.push((raw & 0xff) as u8);
    out.push(((raw >> 8) & 0xff) as u8);
    out.push(((raw >> 16) & 0xff) as u8);
}

pub(crate) fn u30_len_of(v: u32) -> usize {
    if v < 128 {
        1
    } else if v < 16_384 {
        2
    } else if v < 2_097_152 {
        3
    } else if v < 268_435_456 {
        4
    } else {
        5
    }
}

/// Intern one pool-carrying code operand (no output; mirrors the
/// `decodeOnDemand` order the Encoder would trigger).
fn intern_code_operand(
    merger: &mut Merger<'_>,
    file: usize,
    shape: Operand,
    index: u32,
) -> Result<(), MergeError> {
    match shape {
        Operand::Str => {
            merger.intern_string_ref(file, index)?;
        }
        Operand::Ns => {
            merger.intern_ns_ref(file, index)?;
        }
        Operand::Int => {
            let pool = &merger.files[file].pool;
            let v = *pool
                .ints
                .get(index as usize)
                .ok_or_else(|| MergeError::BadIndex(format!("code int {index} out of range")))?;
            merger.pool.intern_int(v);
        }
        Operand::Uint => {
            let pool = &merger.files[file].pool;
            let v = *pool
                .uints
                .get(index as usize)
                .ok_or_else(|| MergeError::BadIndex(format!("code uint {index} out of range")))?;
            merger.pool.intern_uint(v);
        }
        Operand::Double => {
            let pool = &merger.files[file].pool;
            let v = *pool
                .doubles
                .get(index as usize)
                .ok_or_else(|| MergeError::BadIndex(format!("code double {index} out of range")))?;
            merger.pool.intern_double(v);
        }
        Operand::Decimal => {
            let pool = &merger.files[file].pool;
            let v = pool
                .decimals
                .as_ref()
                .and_then(|d| d.get(index as usize))
                .copied()
                .ok_or_else(|| {
                    MergeError::BadIndex(format!("code decimal {index} out of range"))
                })?;
            merger.pool.intern_decimal(v);
        }
        _ => {
            merger.intern_mn_ref(file, index)?;
        }
    }
    Ok(())
}

/// Visit code operands for the intern pass (no output; mirrors the
/// `decodeOnDemand` order the Encoder would trigger).
pub(crate) fn visit_code_operands(
    merger: &mut Merger<'_>,
    file: usize,
    code: &[u8],
) -> Result<(), MergeError> {
    let mut pos = 0usize;
    while pos < code.len() {
        let opcode = code[pos];
        pos += 1;
        match operand_shape(opcode)? {
            Operand::None => {}
            Operand::Byte => {
                pos = pos.checked_add(1).ok_or(MergeError::TruncatedCode)?;
                if pos > code.len() {
                    return Err(MergeError::TruncatedCode);
                }
            }
            Operand::U30 | Operand::DebugLine => {
                read_u30_at(code, &mut pos)?;
            }
            Operand::U30Pair => {
                read_u30_at(code, &mut pos)?;
                read_u30_at(code, &mut pos)?;
            }
            Operand::Branch => {
                read_s24_at(code, &mut pos)?;
            }
            Operand::Switch => {
                read_s24_at(code, &mut pos)?;
                let count = read_u30_at(code, &mut pos)?;
                for _ in 0..count.saturating_add(1) {
                    read_s24_at(code, &mut pos)?;
                }
            }
            shape @ (Operand::Str
            | Operand::Ns
            | Operand::Int
            | Operand::Uint
            | Operand::Double
            | Operand::Decimal
            | Operand::Mn) => {
                let index = read_u30_at(code, &mut pos)?;
                intern_code_operand(merger, file, shape, index)?;
            }
            Operand::MnArgc => {
                let index = read_u30_at(code, &mut pos)?;
                merger.intern_mn_ref(file, index)?;
                read_u30_at(code, &mut pos)?;
            }
            Operand::Method | Operand::MethodArgc | Operand::Class | Operand::ExIndex => {
                read_u30_at(code, &mut pos)?;
                if operand_shape(opcode)? == Operand::MethodArgc {
                    read_u30_at(code, &mut pos)?;
                }
            }
            Operand::DebugFile => {
                let index = read_u30_at(code, &mut pos)?;
                if merger.debug {
                    merger.intern_string_ref(file, index)?;
                }
            }
            Operand::Debug => {
                pos = pos.checked_add(1).ok_or(MergeError::TruncatedCode)?;
                let index = read_u30_at(code, &mut pos)?;
                if merger.debug {
                    merger.intern_string_ref(file, index)?;
                }
                pos = pos.checked_add(1).ok_or(MergeError::TruncatedCode)?;
                read_u30_at(code, &mut pos)?;
                if pos > code.len() {
                    return Err(MergeError::TruncatedCode);
                }
            }
        }
        if pos > code.len() {
            return Err(MergeError::TruncatedCode);
        }
    }
    Ok(())
}
