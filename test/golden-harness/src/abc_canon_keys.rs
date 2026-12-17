//! Static content keys for the canonical ABC hash: pool entries,
//! multinames, metadata, default values and method signatures. Every
//! key is a canonical-encoding byte string (see
//! [`crate::abc_canon::Enc`]); mirrors the key methods of
//! `abc_canon_parse.py`. Method/class keys (which recurse through the
//! reference graph) live in [`crate::abc_canon_encode`].

#![allow(
    clippy::cast_possible_truncation,
    reason = "pool indices are u30 fields bounded by the AVM2 encoding"
)]

use crate::abc_canon::{Abc, Enc, Method, oob};

/// Recursion cap for `TypeName` multiname keys (malformed cycles only;
/// well-formed TypeNames nest a handful of levels).
const MN_DEPTH: u32 = 32;

fn enc1<F: FnOnce(&mut Enc)>(tag: u8, fill: F) -> Vec<u8> {
    let mut e = Enc::new();
    e.tag(tag);
    fill(&mut e);
    e.done()
}

impl Abc {
    /// Int-pool entry key (`i` + value), index 0 = integer 0.
    #[must_use]
    pub(crate) fn key_int(&self, i: u32) -> Vec<u8> {
        match self.ints.get(i as usize) {
            Some(v) => enc1(b'i', |e| e.w_i64(i64::from(*v))),
            None => oob(b'i', i),
        }
    }

    /// Uint-pool entry key, index 0 = 0.
    #[must_use]
    pub(crate) fn key_uint(&self, i: u32) -> Vec<u8> {
        match self.uints.get(i as usize) {
            Some(v) => enc1(b'u', |e| e.w_u64(u64::from(*v))),
            None => oob(b'u', i),
        }
    }

    /// Double-pool entry key (raw IEEE-754 bits), index 0 = +0.0 bits.
    #[must_use]
    pub(crate) fn key_double(&self, i: u32) -> Vec<u8> {
        match self.doubles.get(i as usize) {
            Some(v) => {
                let mut e = Enc::new();
                e.tag(b'd');
                e.b.extend_from_slice(v);
                e.done()
            }
            None => oob(b'd', i),
        }
    }

    /// Decimal-pool entry key (raw 16 bytes), index 0 = zero decimal.
    #[must_use]
    pub(crate) fn key_decimal(&self, i: u32) -> Vec<u8> {
        match self.decimals.get(i as usize) {
            Some(v) => {
                let mut e = Enc::new();
                e.tag(b'e');
                e.b.extend_from_slice(v);
                e.done()
            }
            None => oob(b'e', i),
        }
    }

    /// String-pool entry key, index 0 = empty string. Debug-file names
    /// — reconstructed (`BytecodeEmitter.java:146-174`) or plain
    /// absolutized source paths — have their machine-specific directory
    /// segment masked to `<WORKDIR>` so a `-debug=true` unit compares
    /// by basename (and, for reconstructions, relative path), not by
    /// the temp workdir that compiled it (`ABC-DEBUG-PATH`).
    /// Generated backing-field names (`_<digits><prop>`) have their
    /// digit prefix masked to `<HASH>` (`BACKING-NAME-HASH`): the
    /// reference and the port prefix backing fields with different
    /// hash algorithms, and only the property suffix is content.
    /// The two masks are disjoint (backing names contain no `;`);
    /// every other string keys on its raw bytes.
    #[must_use]
    pub(crate) fn key_string(&self, i: u32) -> Vec<u8> {
        match self.strings.get(i as usize) {
            Some(v) => {
                let masked = crate::parity_mask::normalize_debug_path_bytes(v);
                let masked = crate::parity_mask::normalize_backing_name_bytes(&masked);
                enc1(b's', |e| e.bs(&masked))
            }
            None => oob(b's', i),
        }
    }

    /// Namespace-pool key: index 0 is the null marker `N`; otherwise
    /// `n` + kind byte + string key of the name.
    #[must_use]
    pub(crate) fn key_ns(&self, i: u32) -> Vec<u8> {
        if i == 0 {
            return b"N".to_vec();
        }
        match self.namespaces.get(i as usize) {
            Some(&(kind, name)) => {
                let name_key = self.key_string(name);
                enc1(b'n', |e| {
                    e.w_u8(kind);
                    e.bs(&name_key);
                })
            }
            None => oob(b'n', i),
        }
    }

    /// Namespace-set key: index 0 is the distinct marker `T`; otherwise
    /// `t` + count + sorted namespace keys (a set: order-insensitive,
    /// duplicates counted).
    #[must_use]
    pub(crate) fn key_nsset(&self, i: u32) -> Vec<u8> {
        if i == 0 {
            return b"T".to_vec();
        }
        match self.nssets.get(i as usize) {
            Some(set) => {
                let mut keys: Vec<Vec<u8>> = set.iter().map(|&x| self.key_ns(x)).collect();
                keys.sort();
                enc1(b't', |e| {
                    e.w_u64(keys.len() as u64);
                    for k in &keys {
                        e.bs(k);
                    }
                })
            }
            None => oob(b't', i),
        }
    }

    /// Multiname key: index 0 is the null marker `M`; otherwise the
    /// kind byte plus component keys. `TypeName` recurses into its name
    /// multiname and its parameter multinames (depth-capped).
    #[must_use]
    pub(crate) fn key_mn(&self, i: u32, depth: u32) -> Vec<u8> {
        if i == 0 {
            return b"M".to_vec();
        }
        let Some(Some(mn)) = self.multinames.get(i as usize) else {
            return oob(b'm', i);
        };
        if depth > MN_DEPTH {
            return enc1(0x58, |e| e.w_u64(u64::from(i)));
        }
        let mut e = Enc::new();
        e.tag(mn.kind);
        match mn.kind {
            0x07 | 0x0d => {
                let ns = self.key_ns(mn.a);
                let nm = self.key_string(mn.b);
                e.bs(&ns);
                e.bs(&nm);
            }
            0x09 | 0x0e => {
                let nm = self.key_string(mn.a);
                let set = self.key_nsset(mn.b);
                e.bs(&nm);
                e.bs(&set);
            }
            0x0f | 0x10 => {
                let nm = self.key_string(mn.a);
                e.bs(&nm);
            }
            0x1b | 0x1c => {
                let set = self.key_nsset(mn.a);
                e.bs(&set);
            }
            0x1d => {
                let nm = self.key_mn(mn.a, depth + 1);
                e.bs(&nm);
                e.w_u64(mn.params.len() as u64);
                for &p in &mn.params {
                    let pk = self.key_mn(p, depth + 1);
                    e.bs(&pk);
                }
            }
            _ => {}
        }
        e.done()
    }

    /// Default-value key by `CONSTANT_*` kind: pool kinds resolve to
    /// pool keys (namespace kinds included); all other kinds encode
    /// the kind byte + raw value index as compared content.
    #[must_use]
    pub(crate) fn value_key(&self, kind: u8, val: u32) -> Vec<u8> {
        match kind {
            0x01 => self.key_string(val),
            0x02 => self.key_decimal(val),
            0x03 => self.key_int(val),
            0x04 => self.key_uint(val),
            0x06 => self.key_double(val),
            0x05 | 0x08 | 0x16 | 0x17 | 0x18 | 0x19 | 0x1a => self.key_ns(val),
            _ => enc1(b'v', |e| {
                e.w_u8(kind);
                e.w_u64(u64::from(val));
            }),
        }
    }

    /// Keys of every metadata row, in table order.
    #[must_use]
    pub(crate) fn metadata_keys(&self) -> Vec<Vec<u8>> {
        self.metadatas
            .iter()
            .map(|md| {
                let mut e = Enc::new();
                e.tag(b'E');
                let nk = self.key_string(md.name);
                e.bs(&nk);
                e.w_u64(md.items.len() as u64);
                for &(k, v) in &md.items {
                    let kk = self.key_string(k);
                    e.bs(&kk);
                    let kv = self.key_string(v);
                    e.bs(&kv);
                }
                e.done()
            })
            .collect()
    }

    /// Metadata-table key by index (out-of-range -> marker).
    #[must_use]
    pub(crate) fn key_metadata(i: u32, keys: &[Vec<u8>]) -> Vec<u8> {
        keys.get(i as usize)
            .cloned()
            .unwrap_or_else(|| oob(b'E', i))
    }

    /// Static signature encoding of one method (everything except the
    /// body): return/param multiname keys, name string key, flags,
    /// optional default values, parameter names.
    #[must_use]
    pub(crate) fn sig_enc(&self, m: &Method) -> Vec<u8> {
        let mut e = Enc::new();
        e.tag(b'G');
        let ret = self.key_mn(m.ret, 0);
        e.bs(&ret);
        e.w_u64(m.params.len() as u64);
        for &p in &m.params {
            let pk = self.key_mn(p, 0);
            e.bs(&pk);
        }
        let nk = self.key_string(m.name);
        e.bs(&nk);
        e.w_u8(m.flags);
        e.w_u64(m.opt.len() as u64);
        for &(val, kind) in &m.opt {
            e.w_u8(kind);
            let vk = self.value_key(kind, val);
            e.bs(&vk);
        }
        e.w_u64(m.pnames.len() as u64);
        for &n in &m.pnames {
            let nk = self.key_string(n);
            e.bs(&nk);
        }
        e.done()
    }
}
