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
    op: u8,
    ops: Vec<Opnd>,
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

    /// Count units in permutable runs: maximal consecutive
    /// sequences of >= 2 independent units — either assignment
    /// units `[object push][side-effect-free value][setproperty]`
    /// (style-declaration `this.<prop> = <literal>;` sequences) or
    /// registration-call units `[pure instrs][callproperty]`
    /// (FlexInit style/module registrations) — whose operand keys
    /// are pairwise distinct. Emission order of both sequences is
    /// source/declaration order since phase-out batch 2 (formerly
    /// a Java HashMap/HashSet walk). Unit prefixes are restricted
    /// to pushes and property/local/scope reads — no nested calls
    /// or branches inside a unit — so the sequences are the known
    /// registration patterns, not arbitrary code.
    pub(crate) fn permutable_assignment_triples(&self) -> usize {
        const SETPROPERTY: u8 = 0x61;
        fn is_object_push(op: u8) -> bool {
            // getlocal (0x62), getlocal0..3 (0xD0..0xD3).
            op == 0x62 || (0xD0..=0xD3).contains(&op)
        }
        fn is_pure_value(op: u8) -> bool {
            // Push block (0x20..=0x2F), getlex (0x60), getlocal
            // (0x62), getscopeobject (0x65), getproperty (0x66),
            // getslot (0x6C), findpropstrict (0x5D), getlocal0..3.
            (0x20..=0x2F).contains(&op)
                || matches!(op, 0x5D | 0x60 | 0x62 | 0x65 | 0x66 | 0x6C)
                || (0xD0..=0xD3).contains(&op)
        }
        // Parse one registration-call unit at `at`:
        // `[pure instrs][callproperty|callpropvoid mn]` (the
        // FlexInit inheriting-style/module registration sequences
        // whose order was a Java HashSet walk before phase-out).
        // On success returns (key, next index).
        fn call_unit_at(instrs: &[Instr], at: usize) -> Option<(&[u8], usize)> {
            let mut j = at;
            while is_pure_value(instrs.get(j).map_or(0, |i| i.op)) {
                j += 1;
            }
            if j == at {
                return None;
            }
            let call = instrs.get(j)?;
            if !matches!(call.op, 0x46 | 0x4F) {
                return None;
            }
            match call.ops.first() {
                Some(Opnd::PoolKey(key)) => Some((key.as_slice(), j + 1)),
                _ => None,
            }
        }
        // Parse one array-element unit at `at`: a lone
        // `pushstring` (FlexInit inheriting-style name arrays are
        // emitted as consecutive string pushes into `newarray`).
        fn pushstring_unit_at(instrs: &[Instr], at: usize) -> Option<(&[u8], usize)> {
            let instr = instrs.get(at)?;
            if instr.op != 0x2C {
                return None;
            }
            match instr.ops.first() {
                Some(Opnd::PoolKey(key)) => Some((key.as_slice(), at + 1)),
                _ => None,
            }
        }
        // Parse one assignment unit at `at`; on success returns
        // (key, next index).
        fn unit_at(instrs: &[Instr], at: usize) -> Option<(&[u8], usize)> {
            if !is_object_push(instrs.get(at)?.op) {
                return None;
            }
            let mut j = at + 1;
            if !is_pure_value(instrs.get(j)?.op) {
                return None;
            }
            while is_pure_value(instrs.get(j).map_or(0, |i| i.op)) {
                j += 1;
            }
            let set = instrs.get(j)?;
            if set.op != SETPROPERTY {
                return None;
            }
            match set.ops.first() {
                Some(Opnd::PoolKey(key)) => Some((key.as_slice(), j + 1)),
                _ => None,
            }
        }
        let mut total = 0usize;
        for body in &self.bodies {
            let instrs = &body.instrs;
            let mut i = 0usize;
            while i < instrs.len() {
                let parse = |at: usize| unit_at(instrs, at).or_else(|| call_unit_at(instrs, at));
                let Some((_, first_next)) = parse(i) else {
                    i += 1;
                    continue;
                };
                let mut keys: Vec<&[u8]> = Vec::new();
                let mut j = i;
                loop {
                    let Some((key, next)) = parse(j) else {
                        break;
                    };
                    if keys.contains(&key) {
                        break;
                    }
                    keys.push(key);
                    j = next;
                }
                if keys.len() >= 2 {
                    total += keys.len();
                    i = j;
                } else {
                    i = first_next;
                }
            }
            // Array-literal runs: >= 8 consecutive distinct
            // `pushstring` units (FlexInit style-name arrays). The
            // length floor keeps ordinary two-argument string calls
            // from qualifying.
            let mut run: Vec<&[u8]> = Vec::new();
            for instr in instrs {
                match pushstring_unit_at(std::slice::from_ref(instr), 0) {
                    Some((key, _)) if !run.contains(&key) => run.push(key),
                    _ => {
                        if run.len() >= 8 {
                            total += run.len();
                        }
                        run.clear();
                        if let Some((key, _)) = pushstring_unit_at(std::slice::from_ref(instr), 0) {
                            run.push(key);
                        }
                    }
                }
            }
            if run.len() >= 8 {
                total += run.len();
            }
        }
        total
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
