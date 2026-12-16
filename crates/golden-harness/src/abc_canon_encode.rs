//! Canonical ABC encoding: instruction decode, keyed bodies/traits,
//! and the iterative method/class key computation. Mirrors
//! `abc_canon.py` in `tests/fabricated/gen_shared/`; both produce
//! byte-identical canonical encodings (guarded by shared synthetic
//! vectors asserted in the Rust unit tests and the Python self-check).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    reason = "AVM2 u30/u32 fields and code offsets are bounded by the encoding"
)]

use crate::abc_canon::{Abc, Enc, Exc, Reader, Trait, oob};
use crate::abc_ops::{
    DOM_CLASS, DOM_DECIMAL, DOM_DOUBLE, DOM_EXCEPTION, DOM_INT, DOM_METHOD, DOM_MULTINAME,
    DOM_NAMESPACE, DOM_STRING, DOM_UINT, FORM_DEBUG, FORM_INVALID, FORM_NONE, FORM_S24,
    FORM_SWITCH, FORM_U8, FORM_U30, FORM_U30X2, OP_SPEC,
};
use crate::sha256::sha256_hex;

/// Iterative-refinement rounds for method/class keys. Must match
/// `ROUNDS` in the Python twin.
pub(crate) const ROUNDS: usize = 8;

pub(crate) fn sha(data: &[u8]) -> Vec<u8> {
    sha256_hex(data).into_bytes()
}

/// One decoded instruction operand (pool operands already keyed).
#[derive(Clone, Debug)]
pub(crate) enum Opnd {
    RawU64(u32),
    RawU8(u8),
    PoolKey(Vec<u8>),
    MethodIx(u32),
    ClassIx(u32),
    ExcIx(u32),
    Branch(i64),
    Switch(i64, Vec<i64>),
    Debug(u8, Vec<u8>, u8, u32),
}

/// One decoded instruction.
#[derive(Clone, Debug)]
pub(crate) struct Instr {
    pub(crate) op: u8,
    pub(crate) ops: Vec<Opnd>,
}

/// A body with decoded code, exception keys and traits.
#[derive(Clone, Debug)]
pub(crate) struct Body {
    pub(crate) method: u32,
    pub(crate) max_stack: u32,
    pub(crate) locals: u32,
    pub(crate) init_scope: u32,
    pub(crate) max_scope: u32,
    pub(crate) code_len: usize,
    pub(crate) instrs: Vec<Instr>,
    pub(crate) starts: Vec<u32>,
    pub(crate) exc_keys: Vec<Vec<u8>>,
    pub(crate) traits: Vec<Trait>,
}

fn u30_op(r: &mut Reader<'_>, dom: u8, abc: &Abc) -> Result<Opnd, String> {
    let v = r.u30()?;
    Ok(match dom {
        DOM_METHOD => Opnd::MethodIx(v),
        DOM_CLASS => Opnd::ClassIx(v),
        DOM_EXCEPTION => Opnd::ExcIx(v),
        DOM_STRING => Opnd::PoolKey(abc.key_string(v)),
        DOM_INT => Opnd::PoolKey(abc.key_int(v)),
        DOM_UINT => Opnd::PoolKey(abc.key_uint(v)),
        DOM_DOUBLE => Opnd::PoolKey(abc.key_double(v)),
        DOM_DECIMAL => Opnd::PoolKey(abc.key_decimal(v)),
        DOM_NAMESPACE => Opnd::PoolKey(abc.key_ns(v)),
        DOM_MULTINAME => Opnd::PoolKey(abc.key_mn(v, 0)),
        _ => Opnd::RawU64(v),
    })
}

/// Decode one code slice linearly (operand shapes from [`OP_SPEC`]).
/// Branch targets are absolute code offsets (after-operand base for
/// `s24` branches, instruction base for `lookupswitch`, per the
/// reference decoder); encoding later maps them to instruction indices.
fn decode(code: &[u8], abc: &Abc) -> Result<(Vec<Instr>, Vec<u32>), String> {
    let mut r = Reader::new(code);
    let mut instrs = Vec::new();
    let mut starts = Vec::new();
    while r.pos() < code.len() {
        let pc = r.pos();
        let op = r.u8()?;
        let spec = OP_SPEC[usize::from(op)];
        let (form, dom) = (spec >> 4, spec & 0x0f);
        if form == FORM_INVALID {
            return Err(format!("unknown opcode 0x{op:02x} at {pc}"));
        }
        starts.push(pc as u32);
        let mut ops = Vec::new();
        match form {
            FORM_NONE => {}
            FORM_U8 => ops.push(Opnd::RawU8(r.u8()?)),
            FORM_U30 => ops.push(u30_op(&mut r, dom, abc)?),
            FORM_U30X2 => {
                ops.push(u30_op(&mut r, dom, abc)?);
                ops.push(Opnd::RawU64(r.u30()?));
            }
            FORM_S24 => {
                let off = i64::from(r.s24()?);
                ops.push(Opnd::Branch(r.pos() as i64 + off));
            }
            FORM_SWITCH => {
                let default = pc as i64 + i64::from(r.s24()?);
                let count = r.u30()?;
                let mut cases = Vec::new();
                for _ in 0..=count {
                    cases.push(pc as i64 + i64::from(r.s24()?));
                }
                ops.push(Opnd::Switch(default, cases));
            }
            FORM_DEBUG => {
                let kind = r.u8()?;
                let sidx = r.u30()?;
                let slot = r.u8()?;
                let line = r.u30()?;
                ops.push(Opnd::Debug(kind, abc.key_string(sidx), slot, line));
            }
            _ => return Err(format!("bad operand form {form} for opcode 0x{op:02x}")),
        }
        instrs.push(Instr { op, ops });
    }
    Ok((instrs, starts))
}

/// Encode a code-offset target as its instruction index (`b` tag), or
/// the raw offset (`B` tag) when it lands mid-instruction. A target at
/// exactly `code_len` encodes as one-past-the-last instruction.
fn branch_enc(e: &mut Enc, pc: i64, starts: &[u32], code_len: usize) {
    let at = usize::try_from(pc).ok().and_then(|p| {
        starts
            .binary_search(&(p as u32))
            .ok()
            .filter(|&idx| starts[idx] as usize == p)
    });
    if let Some(idx) = at {
        e.tag(b'b');
        e.w_i64(idx as i64);
    } else if pc == code_len as i64 {
        e.tag(b'b');
        e.w_i64(starts.len() as i64);
    } else {
        e.tag(b'B');
        e.w_i64(pc);
    }
}

pub(crate) fn resolve(keys: Option<&[Vec<u8>]>, idx: u32, placeholder: &[u8], tag: u8) -> Vec<u8> {
    match keys {
        None => placeholder.to_vec(),
        Some(keys) => keys
            .get(idx as usize)
            .cloned()
            .unwrap_or_else(|| oob(tag, idx)),
    }
}

fn exc_key(abc: &Abc, exc: &Exc, starts: &[u32], code_len: usize) -> Vec<u8> {
    let mut e = Enc::new();
    e.tag(0x58);
    for pc in [exc.from, exc.to, exc.target] {
        branch_enc(&mut e, i64::from(pc), starts, code_len);
    }
    let ty = abc.key_mn(exc.ty, 0);
    e.bs(&ty);
    let var = abc.key_mn(exc.var, 0);
    e.bs(&var);
    e.done()
}

/// Canonical encoder over one parsed ABC.
pub(crate) struct Canon {
    pub(crate) abc: Abc,
    pub(crate) md_keys: Vec<Vec<u8>>,
    pub(crate) sigs: Vec<Vec<u8>>,
    pub(crate) bodies: Vec<Body>,
    pub(crate) by_method: Vec<Vec<usize>>,
}

impl Canon {
    pub(crate) fn new(abc: Abc) -> Result<Self, String> {
        let md_keys = abc.metadata_keys();
        let sigs: Vec<Vec<u8>> = abc.methods.iter().map(|m| abc.sig_enc(m)).collect();
        let mut bodies = Vec::new();
        for raw in &abc.bodies {
            let (instrs, starts) = decode(&raw.code, &abc)?;
            let exc_keys = raw
                .excs
                .iter()
                .map(|ex| exc_key(&abc, ex, &starts, raw.code.len()))
                .collect();
            bodies.push(Body {
                method: raw.method,
                max_stack: raw.max_stack,
                locals: raw.locals,
                init_scope: raw.init_scope,
                max_scope: raw.max_scope,
                code_len: raw.code.len(),
                instrs,
                starts,
                exc_keys,
                traits: raw.traits.clone(),
            });
        }
        let mut by_method: Vec<Vec<usize>> = vec![Vec::new(); abc.methods.len()];
        for (bi, body) in bodies.iter().enumerate() {
            if let Some(slot) = by_method.get_mut(body.method as usize) {
                slot.push(bi);
            }
        }
        Ok(Self {
            abc,
            md_keys,
            sigs,
            bodies,
            by_method,
        })
    }

    fn trait_key(
        &self,
        t: &Trait,
        mkeys: Option<&[Vec<u8>]>,
        ckeys: Option<&[Vec<u8>]>,
    ) -> Vec<u8> {
        let abc = &self.abc;
        let mut e = Enc::new();
        e.tag(b'T');
        let nk = abc.key_mn(t.name, 0);
        e.bs(&nk);
        e.w_u8(t.attr);
        match t.attr & 0x0f {
            0 | 6 => {
                e.w_u64(u64::from(t.a));
                let tk = abc.key_mn(t.b, 0);
                e.bs(&tk);
                match t.val {
                    None => e.tag(b'0'),
                    Some((vi, vk)) => {
                        e.tag(b'1');
                        e.w_u8(vk);
                        let vk2 = abc.value_key(vk, vi);
                        e.bs(&vk2);
                    }
                }
            }
            1..=3 | 5 => {
                e.w_u64(u64::from(t.a));
                let rk = resolve(mkeys, t.b, b"@m", b'm');
                e.bs(&rk);
            }
            4 => {
                e.w_u64(u64::from(t.a));
                let rk = resolve(ckeys, t.b, b"@c", b'c');
                e.bs(&rk);
            }
            _ => {}
        }
        e.w_u64(t.md.len() as u64);
        for &idx in &t.md {
            let mk = Abc::key_metadata(idx, &self.md_keys);
            e.bs(&mk);
        }
        e.done()
    }

    pub(crate) fn trait_list(
        &self,
        traits: &[Trait],
        mkeys: Option<&[Vec<u8>]>,
        ckeys: Option<&[Vec<u8>]>,
    ) -> Vec<u8> {
        let mut keys: Vec<Vec<u8>> = traits
            .iter()
            .map(|t| self.trait_key(t, mkeys, ckeys))
            .collect();
        keys.sort();
        let mut e = Enc::new();
        e.w_u64(keys.len() as u64);
        for k in &keys {
            e.bs(k);
        }
        e.done()
    }

    pub(crate) fn body_enc(
        &self,
        body: &Body,
        mkeys: Option<&[Vec<u8>]>,
        ckeys: Option<&[Vec<u8>]>,
    ) -> Vec<u8> {
        let mut e = Enc::new();
        e.tag(b'B');
        e.w_u64(u64::from(body.max_stack));
        e.w_u64(u64::from(body.locals));
        e.w_u64(u64::from(body.init_scope));
        e.w_u64(u64::from(body.max_scope));
        e.w_u64(body.instrs.len() as u64);
        for instr in &body.instrs {
            e.w_u8(instr.op);
            for o in &instr.ops {
                match o {
                    Opnd::RawU64(v) => {
                        e.tag(b'u');
                        e.w_u64(u64::from(*v));
                    }
                    Opnd::RawU8(v) => {
                        e.tag(b'y');
                        e.w_u8(*v);
                    }
                    Opnd::PoolKey(k) => {
                        e.tag(b'p');
                        e.bs(k);
                    }
                    Opnd::MethodIx(idx) => {
                        e.tag(b'm');
                        let rk = resolve(mkeys, *idx, b"@m", b'm');
                        e.bs(&rk);
                    }
                    Opnd::ClassIx(idx) => {
                        e.tag(b'c');
                        let rk = resolve(ckeys, *idx, b"@c", b'c');
                        e.bs(&rk);
                    }
                    Opnd::ExcIx(idx) => {
                        e.tag(b'e');
                        let ek = body
                            .exc_keys
                            .get(*idx as usize)
                            .cloned()
                            .unwrap_or_else(|| oob(b'e', *idx));
                        e.bs(&ek);
                    }
                    Opnd::Branch(pc) => branch_enc(&mut e, *pc, &body.starts, body.code_len),
                    Opnd::Switch(default, cases) => {
                        e.tag(b'w');
                        branch_enc(&mut e, *default, &body.starts, body.code_len);
                        e.w_u64(cases.len() as u64);
                        for pc in cases {
                            branch_enc(&mut e, *pc, &body.starts, body.code_len);
                        }
                    }
                    Opnd::Debug(kind, skey, slot, line) => {
                        e.tag(b'd');
                        e.w_u8(*kind);
                        e.bs(skey);
                        e.w_u8(*slot);
                        e.w_u64(u64::from(*line));
                    }
                }
            }
        }
        e.w_u64(body.exc_keys.len() as u64);
        let mut excs = body.exc_keys.clone();
        excs.sort();
        for k in &excs {
            e.bs(k);
        }
        let tl = self.trait_list(&body.traits, mkeys, ckeys);
        e.b.extend_from_slice(&tl);
        e.done()
    }
}
