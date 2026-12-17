//! `ConstantPool` port (`macromedia.abc.ConstantPool` + `Scanner`
//! pool section).
//!
//! Pools are stored 1-based exactly like the file layout: index 0 is the
//! reserved dummy (`0` = "absent" for most index fields, `null`/wildcard
//! for names). Counts on the wire include the dummy slot, so a count of `0`
//! means an empty pool and a count of `n` fills indices `1..n`.
//!
//! Strings and doubles are kept as raw bytes/bits so a decode→encode pass
//! is bit-exact (UTF-8 is validated on access, not normalized on decode).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "constant-pool counts and TypeName arity are u30 fields bounded by the AVM2 encoding"
)]

use crate::reader::{Error, Reader, Writer};

/// `ActionBlockConstants.MINORwithDECIMAL`: decimal pool present iff
/// `minor >= 17` (Flex emits `minor = 16`, so real SWF ABC has none).
pub const MINOR_WITH_DECIMAL: u16 = 17;

/// FFDec `ABC.hasFloatSupport` (`ABC.java:920`): the float pool
/// section (after decimals, before strings) is present iff the
/// ABC version is at least (47, 16). The float4 pool section is
/// never read (`hasFloat4Support()` is always false upstream).
#[must_use]
pub const fn has_float_support(major: u16, minor: u16) -> bool {
    major > 47 || (major == 47 && minor >= 16)
}

// Constant kinds (`ActionBlockConstants`).
pub const C_UTF8: u8 = 0x01;
pub const C_DECIMAL: u8 = 0x02;
pub const C_INTEGER: u8 = 0x03;
pub const C_UINTEGER: u8 = 0x04;
pub const C_PRIVATE_NS: u8 = 0x05;
pub const C_DOUBLE: u8 = 0x06;
pub const C_QNAME: u8 = 0x07;
pub const C_NAMESPACE: u8 = 0x08;
pub const C_MULTINAME: u8 = 0x09;
pub const C_FALSE: u8 = 0x0a;
pub const C_TRUE: u8 = 0x0b;
pub const C_NULL: u8 = 0x0c;
pub const C_QNAME_A: u8 = 0x0d;
pub const C_MULTINAME_A: u8 = 0x0e;
pub const C_RTQNAME: u8 = 0x0f;
pub const C_RTQNAME_A: u8 = 0x10;
pub const C_RTQNAME_L: u8 = 0x11;
pub const C_RTQNAME_LA: u8 = 0x12;
pub const C_NS_SET: u8 = 0x15;
pub const C_PACKAGE_NS: u8 = 0x16;
pub const C_PACKAGE_INTERNAL_NS: u8 = 0x17;
pub const C_PROTECTED_NS: u8 = 0x18;
pub const C_EXPLICIT_NS: u8 = 0x19;
pub const C_STATIC_PROTECTED_NS: u8 = 0x1a;
pub const C_MULTINAME_L: u8 = 0x1b;
pub const C_MULTINAME_LA: u8 = 0x1c;
pub const C_TYPE_NAME: u8 = 0x1d;

/// A multiname constant: one of 12 shapes over namespace/name indices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Multiname {
    QName { ns: u32, name: u32 },
    QNameA { ns: u32, name: u32 },
    RTQName { name: u32 },
    RTQNameA { name: u32 },
    RTQNameL,
    RTQNameLA,
    Multiname { name: u32, ns_set: u32 },
    MultinameA { name: u32, ns_set: u32 },
    MultinameL { ns_set: u32 },
    MultinameLA { ns_set: u32 },
    TypeName { name: u32, params: Vec<u32> },
}

impl Multiname {
    #[must_use]
    pub fn kind(&self) -> u8 {
        match self {
            Self::QName { .. } => C_QNAME,
            Self::QNameA { .. } => C_QNAME_A,
            Self::RTQName { .. } => C_RTQNAME,
            Self::RTQNameA { .. } => C_RTQNAME_A,
            Self::RTQNameL => C_RTQNAME_L,
            Self::RTQNameLA => C_RTQNAME_LA,
            Self::Multiname { .. } => C_MULTINAME,
            Self::MultinameA { .. } => C_MULTINAME_A,
            Self::MultinameL { .. } => C_MULTINAME_L,
            Self::MultinameLA { .. } => C_MULTINAME_LA,
            Self::TypeName { .. } => C_TYPE_NAME,
        }
    }

    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        let kind = r.read_u8()?;
        match kind {
            C_QNAME => Ok(Self::QName {
                ns: r.read_u30()?,
                name: r.read_u30()?,
            }),
            C_QNAME_A => Ok(Self::QNameA {
                ns: r.read_u30()?,
                name: r.read_u30()?,
            }),
            C_RTQNAME => Ok(Self::RTQName {
                name: r.read_u30()?,
            }),
            C_RTQNAME_A => Ok(Self::RTQNameA {
                name: r.read_u30()?,
            }),
            C_RTQNAME_L => Ok(Self::RTQNameL),
            C_RTQNAME_LA => Ok(Self::RTQNameLA),
            C_MULTINAME => Ok(Self::Multiname {
                name: r.read_u30()?,
                ns_set: r.read_u30()?,
            }),
            // Wire order for Multiname is name THEN ns_set (Decoder header
            // comment); Scanner skips both without naming them.
            C_MULTINAME_A => Ok(Self::MultinameA {
                name: r.read_u30()?,
                ns_set: r.read_u30()?,
            }),
            C_MULTINAME_L => Ok(Self::MultinameL {
                ns_set: r.read_u30()?,
            }),
            C_MULTINAME_LA => Ok(Self::MultinameLA {
                ns_set: r.read_u30()?,
            }),
            C_TYPE_NAME => {
                let name = r.read_u30()?;
                let count = r.read_u30()?;
                let mut params = Vec::with_capacity(count.min(1024) as usize);
                for _ in 0..count {
                    params.push(r.read_u30()?);
                }
                Ok(Self::TypeName { name, params })
            }
            other => Err(Error::InvalidData(format!(
                "bad multiname kind 0x{other:02x} at offset {}",
                r.pos()
            ))),
        }
    }

    fn encode(&self, w: &mut Writer) {
        w.write_u8(self.kind());
        match self {
            Self::QName { ns, name } | Self::QNameA { ns, name } => {
                w.write_u30(*ns);
                w.write_u30(*name);
            }
            Self::RTQName { name } | Self::RTQNameA { name } => {
                w.write_u30(*name);
            }
            Self::RTQNameL | Self::RTQNameLA => {}
            Self::Multiname { name, ns_set } | Self::MultinameA { name, ns_set } => {
                w.write_u30(*name);
                w.write_u30(*ns_set);
            }
            Self::MultinameL { ns_set } | Self::MultinameLA { ns_set } => {
                w.write_u30(*ns_set);
            }
            Self::TypeName { name, params } => {
                w.write_u30(*name);
                w.write_u30(params.len() as u32);
                for p in params {
                    w.write_u30(*p);
                }
            }
        }
    }
}

/// Decoded constant pool. Index 0 of every vec is the dummy entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstantPool {
    pub ints: Vec<i32>,
    pub uints: Vec<u32>,
    /// Raw IEEE-754 bits (NaN payloads preserved).
    pub doubles: Vec<u64>,
    /// Raw 16-byte decimal128 values; `None` when `minor < 17`.
    pub decimals: Option<Vec<[u8; 16]>>,
    /// Raw UTF-8 bytes (never re-encoded on a round-trip).
    pub strings: Vec<Vec<u8>>,
    /// `(kind, name_index)`.
    pub namespaces: Vec<(u8, u32)>,
    pub ns_sets: Vec<Vec<u32>>,
    pub multinames: Vec<Multiname>,
}

impl ConstantPool {
    fn read_count(r: &mut Reader<'_>) -> Result<usize, Error> {
        Ok(r.read_u30()? as usize)
    }

    /// Decode one pool section; mirrors `Scanner.scan*Constants`.
    pub fn decode(r: &mut Reader<'_>, has_decimal: bool) -> Result<Self, Error> {
        Ok(Self::decode_inner(r, has_decimal, false)?.0)
    }

    /// Decode with the float pool section consumed when
    /// `has_float` (see [`has_float_support`]); returns the pool
    /// plus the 1-based f32-bits float entries (empty when the
    /// section is absent). Floats live outside `ConstantPool`
    /// so existing pool literals are unaffected (FFDec keeps
    /// them in its pool object; the structured model carries
    /// them on the side).
    pub fn decode_with_floats(
        r: &mut Reader<'_>,
        has_decimal: bool,
        has_float: bool,
    ) -> Result<(Self, Vec<u32>), Error> {
        Self::decode_inner(r, has_decimal, has_float)
    }

    fn decode_inner(
        r: &mut Reader<'_>,
        has_decimal: bool,
        has_float: bool,
    ) -> Result<(Self, Vec<u32>), Error> {
        let mut ints = vec![0i32; Self::read_count(r)?];
        for v in ints.iter_mut().skip(1) {
            *v = r.read_int()?;
        }
        let mut uints = vec![0u32; Self::read_count(r)?];
        for v in uints.iter_mut().skip(1) {
            *v = r.read_u30()?;
        }
        let mut doubles = vec![0u64; Self::read_count(r)?];
        for v in doubles.iter_mut().skip(1) {
            *v = r.read_double_bits()?;
        }
        let decimals = if has_decimal {
            let mut v = vec![[0u8; 16]; Self::read_count(r)?];
            for item in v.iter_mut().skip(1) {
                item.copy_from_slice(r.read_bytes(16)?);
            }
            Some(v)
        } else {
            None
        };
        // Float pool (FFDec `ABC.java:1065`): u30 count, then
        // count-1 little-endian f32 bit patterns (`readFloat` =
        // `Float.intBitsToFloat(readUI32())`).
        let floats = if has_float {
            let mut v = vec![0u32; Self::read_count(r)?];
            for item in v.iter_mut().skip(1) {
                let b = r.read_bytes(4)?;
                *item = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            }
            v
        } else {
            Vec::new()
        };
        let mut strings = vec![Vec::new(); Self::read_count(r)?];
        for v in strings.iter_mut().skip(1) {
            let len = r.read_u30()? as usize;
            *v = r.read_bytes_owned(len)?;
        }
        let mut namespaces = vec![(0u8, 0u32); Self::read_count(r)?];
        for v in namespaces.iter_mut().skip(1) {
            let kind = r.read_u8()?;
            let name = r.read_u30()?;
            *v = (kind, name);
        }
        let mut ns_sets = vec![Vec::new(); Self::read_count(r)?];
        for v in ns_sets.iter_mut().skip(1) {
            let count = r.read_u30()?;
            let mut set = Vec::with_capacity(count.min(1024) as usize);
            for _ in 0..count {
                set.push(r.read_u30()?);
            }
            *v = set;
        }
        // Dummy index 0: Java stores `mnpositions[0] = 0` (unused); use a
        // QName placeholder so the vec length still equals the wire count.
        let mut multinames = vec![Multiname::QName { ns: 0, name: 0 }; Self::read_count(r)?];
        for v in multinames.iter_mut().skip(1) {
            *v = Multiname::decode(r)?;
        }
        Ok((
            Self {
                ints,
                uints,
                doubles,
                decimals,
                strings,
                namespaces,
                ns_sets,
                multinames,
            },
            floats,
        ))
    }

    /// Canonical re-encode (minimal `u30`s, raw string/double bytes).
    /// mxmlc emits minimal forms via `writeU32`, so real files re-encode
    /// byte-identically (see spike report). Empty int/uint/double pools
    /// encode as count `0` (no dummy entry); populated pools count the
    /// index-0 dummy like everything else.
    pub fn encode(&self, w: &mut Writer) {
        self.encode_inner(w, None);
    }

    /// Encode with a float pool section written between the
    /// decimal and string sections (the wire position FFDec
    /// reads/writes under `hasFloatSupport`); `floats` is the
    /// 1-based entry list from [`Self::decode_with_floats`]
    /// (empty writes count 0 after the gate).
    pub fn encode_with_floats(&self, w: &mut Writer, floats: &[u32]) {
        self.encode_inner(w, Some(floats));
    }

    fn encode_inner(&self, w: &mut Writer, floats: Option<&[u32]>) {
        w.write_u30(pool_count(self.ints.len()));
        for v in self.ints.iter().skip(1) {
            w.write_int(*v);
        }
        w.write_u30(pool_count(self.uints.len()));
        for v in self.uints.iter().skip(1) {
            w.write_u30(*v);
        }
        w.write_u30(pool_count(self.doubles.len()));
        for v in self.doubles.iter().skip(1) {
            w.write_double_bits(*v);
        }
        if let Some(decimals) = &self.decimals {
            w.write_u30(decimals.len() as u32);
            for d in decimals.iter().skip(1) {
                w.write_bytes(d);
            }
        }
        if let Some(floats) = floats {
            w.write_u30(floats.len() as u32);
            for v in floats.iter().skip(1) {
                w.write_bytes(&v.to_le_bytes());
            }
        }
        w.write_u30(self.strings.len() as u32);
        for s in self.strings.iter().skip(1) {
            w.write_u30(s.len() as u32);
            w.write_bytes(s);
        }
        w.write_u30(self.namespaces.len() as u32);
        for (kind, name) in self.namespaces.iter().skip(1) {
            w.write_u8(*kind);
            w.write_u30(*name);
        }
        w.write_u30(pool_count(self.ns_sets.len()));
        for set in self.ns_sets.iter().skip(1) {
            w.write_u30(set.len() as u32);
            for ns in set {
                w.write_u30(*ns);
            }
        }
        w.write_u30(self.multinames.len() as u32);
        for mn in self.multinames.iter().skip(1) {
            mn.encode(w);
        }
    }

    /// Borrow string `index` as UTF-8 (index 0 → `None`, like Java `null`).
    #[must_use]
    pub fn get_string(&self, index: usize) -> Option<Result<&str, std::str::Utf8Error>> {
        if index == 0 {
            return None;
        }
        self.strings.get(index).map(|b| std::str::from_utf8(b))
    }

    /// Total interned entries (excludes the 7 dummy slots), mirroring
    /// Java `ConstantPool.size()`.
    #[must_use]
    pub fn entry_count(&self) -> usize {
        let non_empty = |n: usize| n.saturating_sub(1);
        non_empty(self.ints.len())
            + non_empty(self.uints.len())
            + non_empty(self.doubles.len())
            + self.decimals.as_ref().map_or(0, |d| non_empty(d.len()))
            + non_empty(self.strings.len())
            + non_empty(self.namespaces.len())
            + non_empty(self.ns_sets.len())
            + non_empty(self.multinames.len())
    }
}

/// Pool count for the file layout: index 0 is a reserved dummy that is
/// only written when the pool has real entries (mxmlc writes count `0`
/// for empty int/uint/double pools).
fn pool_count(with_dummy: usize) -> u32 {
    if with_dummy <= 1 {
        0
    } else {
        with_dummy as u32
    }
}
