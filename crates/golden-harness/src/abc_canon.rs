//! Canonical ABC content hash (Tier A): parse half.
//!
//! The fabricated harness judges `DoABC` tags by this module's canonical
//! content hash instead of raw tag size, so constant-pool / method /
//! trait renumbering (which changes `u30` index widths, hence tag sizes)
//! does not register as a divergence, while every real content difference
//! (opcode, namespace kind, a missing string, `max_stack`, …) still does.
//!
//! Hash design (identical in the Python bless twin
//! `tests/fabricated/gen_shared/abc_canon.py`): every pool/table index is
//! replaced by a recursive content key — string = raw bytes, namespace =
//! `(kind, string key)`, multiname from its components (`TypeName`
//! recurses into its parameter multinames), metadata = string-keyed
//! items. Method and class (instance+class pair) keys are SHA-256 hashes
//! whose inputs embed neighbor keys; because call/class graphs cycle (a
//! method may call itself), keys are computed by bounded iterative
//! refinement (WL coloring): round 0 resolves method/class references to
//! typed placeholders, each further round substitutes the previous
//! round's keys, `ROUNDS` rounds total ([`crate::abc_canon_encode`]).
//! Instruction immediates are keyed likewise: pool operands -> pool keys,
//! `newfunction`/`callstatic` -> method key, `newclass`/`callinterface`
//! -> class key, `newcatch` -> exception-entry key. Branch, `lookupswitch`
//! and exception targets encode the target *instruction index*, not the
//! byte displacement (immediate widths shift under renumbering).
//! Everything else — opcodes, raw immediates, `max_stack`, locals, scope
//! depths, slot/disp ids, debug operands (string operand keyed) — stays
//! compared as-is. Constant pools, trait lists, method lists, class
//! pairs, script lists, exception lists and body lists compare as
//! multisets (sorted keys, duplicates counted). This half parses ABC
//! bytes into pool/method/trait/body structures and computes the static
//! pool keys; encoding lives in [`crate::abc_canon_encode`].

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "AVM2 u30/u32 fields are bounded by the encoding; casts mirror the Java reader"
)]

pub use crate::abc_canon_hash::{
    abc_sha256, doabc_debug_path_shape, doabc_phaseout_order_shape, doabc_sha256,
    swf_doabc_payloads, swf_doabc_sha256,
};

/// Little-endian cursor over ABC bytes (Java `BytecodeBuffer` semantics,
/// including the wrapping fifth `u30` byte — see `abc::reader`).
pub(crate) struct Reader<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(d: &'a [u8]) -> Self {
        Self { d, p: 0 }
    }

    pub(crate) fn pos(&self) -> usize {
        self.p
    }

    pub(crate) fn len(&self) -> usize {
        self.d.len()
    }

    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self
            .p
            .checked_add(n)
            .ok_or_else(|| "eof overflow".to_string())?;
        if end > self.d.len() {
            return Err(format!("eof at {} (need {n})", self.p));
        }
        let out = &self.d[self.p..end];
        self.p = end;
        Ok(out)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    pub(crate) fn u16(&mut self) -> Result<u16, String> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    /// Variable-length unsigned int; stepwise form mirrors Java `readU32`.
    pub(crate) fn u30(&mut self) -> Result<u32, String> {
        let mut result = u32::from(self.u8()?);
        if result & 0x80 == 0 {
            return Ok(result);
        }
        result = (result & 0x7f) | (u32::from(self.u8()?) << 7);
        if result & 0x4000 == 0 {
            return Ok(result);
        }
        result = (result & 0x3fff) | (u32::from(self.u8()?) << 14);
        if result & 0x20_0000 == 0 {
            return Ok(result);
        }
        result = (result & 0x1f_ffff) | (u32::from(self.u8()?) << 21);
        if result & 0x1000_0000 == 0 {
            return Ok(result);
        }
        let fifth = u32::from(self.u8()?);
        Ok((result & 0x0fff_ffff) | fifth.wrapping_shl(28))
    }

    pub(crate) fn s32(&mut self) -> Result<i32, String> {
        Ok(self.u30()?.cast_signed())
    }

    pub(crate) fn s24(&mut self) -> Result<i32, String> {
        let b = self.take(3)?;
        let raw = i32::from(b[0]) | (i32::from(b[1]) << 8) | (i32::from(b[2]) << 16);
        Ok((raw << 8) >> 8)
    }
}

/// Canonical-encoding writer: domain tags, fixed-width LE scalars, and
/// length-prefixed byte strings/keys. Mirrors `Enc` in the Python twin.
#[derive(Default)]
pub(crate) struct Enc {
    pub b: Vec<u8>,
}

impl Enc {
    pub(crate) fn new() -> Self {
        Self { b: Vec::new() }
    }

    pub(crate) fn tag(&mut self, tag: u8) {
        self.b.push(tag);
    }

    pub(crate) fn w_u8(&mut self, v: u8) {
        self.b.push(v);
    }

    pub(crate) fn w_u64(&mut self, v: u64) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }

    pub(crate) fn w_i64(&mut self, v: i64) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }

    pub(crate) fn bs(&mut self, data: &[u8]) {
        self.w_u64(data.len() as u64);
        self.b.extend_from_slice(data);
    }

    pub(crate) fn done(self) -> Vec<u8> {
        self.b
    }
}

/// Out-of-range pool/table index key: `?` + domain byte + raw index.
/// (Invalid ABCs only; keeps resolution total and deterministic.)
#[must_use]
pub(crate) fn oob(tag: u8, idx: u32) -> Vec<u8> {
    let mut e = Enc::new();
    e.tag(b'?');
    e.b.push(tag);
    e.w_u64(u64::from(idx));
    e.done()
}

/// One multiname constant. Field meaning by `kind` byte:
/// QName/QNameA `a`=ns `b`=name; Multiname{,A} `a`=name `b`=nsset;
/// RTQName{,A} `a`=name; RTQNameL{,A} none; MultinameL{,A} `a`=nsset;
/// TypeName `a`=name multiname, `params`=parameter multinames.
#[derive(Clone, Debug)]
pub(crate) struct Mn {
    pub kind: u8,
    pub a: u32,
    pub b: u32,
    pub params: Vec<u32>,
}

/// Method signature row. `opt` holds `(value_index, kind)` pairs;
/// `pnames` is empty unless the param-names flag is set.
#[derive(Clone, Debug)]
pub(crate) struct Method {
    pub ret: u32,
    pub params: Vec<u32>,
    pub name: u32,
    pub flags: u8,
    pub opt: Vec<(u32, u8)>,
    pub pnames: Vec<u32>,
}

/// Metadata table row: name string index + `(key, value)` string pairs.
#[derive(Clone, Debug)]
pub(crate) struct Metadata {
    pub name: u32,
    pub items: Vec<(u32, u32)>,
}

/// One trait. `a`/`b` are slot/disp and type/method/class indices by
/// kind (slot/const: type; method/getter/setter/function: method;
/// class: class). `val` is `(value_index, kind)` for slot/const traits
/// with a present default (`vindex != 0` on the wire).
#[derive(Clone, Debug)]
pub(crate) struct Trait {
    pub name: u32,
    pub attr: u8,
    pub a: u32,
    pub b: u32,
    pub val: Option<(u32, u8)>,
    pub md: Vec<u32>,
}

/// Instance row (paired with `Class` by position).
#[derive(Clone, Debug)]
pub(crate) struct Instance {
    pub name: u32,
    pub sup: u32,
    pub flags: u8,
    pub prot: Option<u32>,
    pub ifaces: Vec<u32>,
    pub iinit: u32,
    pub traits: Vec<Trait>,
}

/// Class row (paired with `Instance` by position).
#[derive(Clone, Debug)]
pub(crate) struct Class {
    pub cinit: u32,
    pub traits: Vec<Trait>,
}

/// Script row.
#[derive(Clone, Debug)]
pub(crate) struct Script {
    pub init: u32,
    pub traits: Vec<Trait>,
}

/// Exception table row; `from`/`to`/`target` are absolute code offsets.
#[derive(Clone, Debug)]
pub(crate) struct Exc {
    pub from: u32,
    pub to: u32,
    pub target: u32,
    pub ty: u32,
    pub var: u32,
}

/// Method body row with the raw code slice (decoded by the encode half).
#[derive(Clone, Debug)]
pub(crate) struct BodyRaw {
    pub method: u32,
    pub max_stack: u32,
    pub locals: u32,
    pub init_scope: u32,
    pub max_scope: u32,
    pub code: Vec<u8>,
    pub excs: Vec<Exc>,
    pub traits: Vec<Trait>,
}

/// A parsed ABC file. Every pool vec keeps the index-0 dummy at slot 0
/// (a wire count of 0 yields just the dummy), so index 0 always resolves
/// to the pool's null content and indices `>= 1` are the real entries.
#[derive(Clone, Debug)]
pub(crate) struct Abc {
    pub minor: u16,
    pub major: u16,
    pub ints: Vec<i32>,
    pub uints: Vec<u32>,
    pub doubles: Vec<[u8; 8]>,
    pub decimals: Vec<[u8; 16]>,
    pub strings: Vec<Vec<u8>>,
    pub namespaces: Vec<(u8, u32)>,
    pub nssets: Vec<Vec<u32>>,
    pub multinames: Vec<Option<Mn>>,
    pub methods: Vec<Method>,
    pub metadatas: Vec<Metadata>,
    pub instances: Vec<Instance>,
    pub classes: Vec<Class>,
    pub scripts: Vec<Script>,
    pub bodies: Vec<BodyRaw>,
}
