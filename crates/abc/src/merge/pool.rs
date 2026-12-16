//! Merged pool builder (mirrors `IndexHistory` lazy interning order).

use std::collections::HashMap;

use crate::constant_pool::{ConstantPool, Multiname};
use crate::reader::Writer;

use super::MergeError;

/// Structural key for a multiname over *merged* sub-indices.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct MnKey(pub(crate) u8, pub(crate) Vec<u32>);

fn mn_key(mn: &Multiname) -> MnKey {
    match mn {
        Multiname::QName { ns, name } | Multiname::QNameA { ns, name } => {
            MnKey(mn.kind(), vec![*ns, *name])
        }
        Multiname::RTQName { name } | Multiname::RTQNameA { name } => MnKey(mn.kind(), vec![*name]),
        Multiname::RTQNameL | Multiname::RTQNameLA => MnKey(mn.kind(), Vec::new()),
        Multiname::Multiname { name, ns_set } | Multiname::MultinameA { name, ns_set } => {
            MnKey(mn.kind(), vec![*name, *ns_set])
        }
        Multiname::MultinameL { ns_set } | Multiname::MultinameLA { ns_set } => {
            MnKey(mn.kind(), vec![*ns_set])
        }
        Multiname::TypeName { name, params } => {
            let mut v = Vec::with_capacity(params.len() + 1);
            v.push(*name);
            v.extend_from_slice(params);
            MnKey(mn.kind(), v)
        }
    }
}

#[derive(Default)]
pub(crate) struct MergedPool {
    pub(crate) ints: Vec<i32>,
    pub(crate) int_map: HashMap<i32, u32>,
    pub(crate) uints: Vec<u32>,
    pub(crate) uint_map: HashMap<u32, u32>,
    pub(crate) doubles: Vec<u64>,
    pub(crate) double_map: HashMap<u64, u32>,
    pub(crate) decimals: Vec<[u8; 16]>,
    pub(crate) decimal_map: HashMap<[u8; 16], u32>,
    pub(crate) strings: Vec<Vec<u8>>,
    pub(crate) string_map: HashMap<Vec<u8>, u32>,
    pub(crate) namespaces: Vec<(u8, u32)>,
    pub(crate) ns_map: HashMap<(u8, u32), u32>,
    /// Private namespaces keyed by occurrence (`(file, old index)`), never
    /// deduped by value (`ConstantPool.NS.equals` identity rule).
    pub(crate) private_ns_map: HashMap<(usize, u32), u32>,
    pub(crate) nssets: Vec<Vec<u32>>,
    pub(crate) nsset_map: HashMap<Vec<u32>, u32>,
    pub(crate) multinames: Vec<Multiname>,
    pub(crate) mn_map: HashMap<MnKey, u32>,
}

impl MergedPool {
    pub(crate) fn new() -> Self {
        Self {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: vec![[0u8; 16]],
            strings: vec![Vec::new()],
            namespaces: vec![(0, 0)],
            nssets: vec![Vec::new()],
            multinames: vec![Multiname::QName { ns: 0, name: 0 }],
            ..Self::default()
        }
    }

    pub(crate) fn intern_int(&mut self, v: i32) -> u32 {
        if let Some(&i) = self.int_map.get(&v) {
            return i;
        }
        let i = self.ints.len() as u32;
        self.ints.push(v);
        self.int_map.insert(v, i);
        i
    }

    pub(crate) fn intern_uint(&mut self, v: u32) -> u32 {
        if let Some(&i) = self.uint_map.get(&v) {
            return i;
        }
        let i = self.uints.len() as u32;
        self.uints.push(v);
        self.uint_map.insert(v, i);
        i
    }

    pub(crate) fn intern_double(&mut self, bits: u64) -> u32 {
        if let Some(&i) = self.double_map.get(&bits) {
            return i;
        }
        let i = self.doubles.len() as u32;
        self.doubles.push(bits);
        self.double_map.insert(bits, i);
        i
    }

    pub(crate) fn intern_decimal(&mut self, v: [u8; 16]) -> u32 {
        if let Some(&i) = self.decimal_map.get(&v) {
            return i;
        }
        let i = self.decimals.len() as u32;
        self.decimals.push(v);
        self.decimal_map.insert(v, i);
        i
    }

    pub(crate) fn intern_string(&mut self, bytes: &[u8]) -> u32 {
        if let Some(&i) = self.string_map.get(bytes) {
            return i;
        }
        let i = self.strings.len() as u32;
        self.strings.push(bytes.to_vec());
        self.string_map.insert(bytes.to_vec(), i);
        i
    }

    pub(crate) fn intern_ns_raw(&mut self, kind: u8, name: u32) -> u32 {
        if let Some(&i) = self.ns_map.get(&(kind, name)) {
            return i;
        }
        let i = self.namespaces.len() as u32;
        self.namespaces.push((kind, name));
        self.ns_map.insert((kind, name), i);
        i
    }

    /// Intern a private namespace by *occurrence* (`ConstantPool.NS.equals`:
    /// private namespaces compare by byte-range identity — the same decoded
    /// `(file, old index)` — never by value, so duplicate `(5, 0)` entries
    /// from distinct source indices all survive the merge). A repeated
    /// reference to one old index reuses its entry (`IndexHistory.map`).
    pub(crate) fn intern_private_ns(&mut self, file: usize, old_index: u32, name: u32) -> u32 {
        if let Some(&i) = self.private_ns_map.get(&(file, old_index)) {
            return i;
        }
        let i = self.namespaces.len() as u32;
        self.namespaces
            .push((crate::constant_pool::C_PRIVATE_NS, name));
        self.private_ns_map.insert((file, old_index), i);
        i
    }

    pub(crate) fn intern_nsset_raw(&mut self, set: Vec<u32>) -> u32 {
        if let Some(&i) = self.nsset_map.get(&set) {
            return i;
        }
        let i = self.nssets.len() as u32;
        self.nssets.push(set.clone());
        self.nsset_map.insert(set, i);
        i
    }

    pub(crate) fn intern_mn_raw(&mut self, mn: Multiname) -> u32 {
        let key = mn_key(&mn);
        if let Some(&i) = self.mn_map.get(&key) {
            return i;
        }
        let i = self.multinames.len() as u32;
        self.multinames.push(mn);
        self.mn_map.insert(key, i);
        i
    }
}

pub(crate) fn pool_string(pool: &ConstantPool, index: u32) -> Result<Option<Vec<u8>>, MergeError> {
    if index == 0 {
        return Ok(None);
    }
    pool.strings
        .get(index as usize)
        .cloned()
        .map(Some)
        .ok_or_else(|| {
            MergeError::BadIndex(format!(
                "string {index} out of range (len {})",
                pool.strings.len()
            ))
        })
}

/// Wire count for a 1-based pool vec: `0` when only the dummy (or truly
/// empty) is present, else the length.
pub(crate) fn merged_count<T>(v: &[T]) -> usize {
    if v.len() <= 1 { 0 } else { v.len() }
}

/// Write a section/entry count as `u30` (fails loudly on absurd sizes).
pub(crate) fn write_count(w: &mut Writer, len: usize) -> Result<(), MergeError> {
    w.write_u30(
        u32::try_from(len).map_err(|_| MergeError::BadIndex("too many entries".to_string()))?,
    );
    Ok(())
}

pub(crate) trait MultinameEncode {
    fn encode_for_merge(&self, w: &mut Writer);
}

impl MultinameEncode for Multiname {
    fn encode_for_merge(&self, w: &mut Writer) {
        match self {
            Multiname::QName { ns, name } => {
                w.write_u8(crate::constant_pool::C_QNAME);
                w.write_u30(*ns);
                w.write_u30(*name);
            }
            Multiname::QNameA { ns, name } => {
                w.write_u8(crate::constant_pool::C_QNAME_A);
                w.write_u30(*ns);
                w.write_u30(*name);
            }
            Multiname::RTQName { name } => {
                w.write_u8(crate::constant_pool::C_RTQNAME);
                w.write_u30(*name);
            }
            Multiname::RTQNameA { name } => {
                w.write_u8(crate::constant_pool::C_RTQNAME_A);
                w.write_u30(*name);
            }
            Multiname::RTQNameL => {
                w.write_u8(crate::constant_pool::C_RTQNAME_L);
            }
            Multiname::RTQNameLA => {
                w.write_u8(crate::constant_pool::C_RTQNAME_LA);
            }
            Multiname::Multiname { name, ns_set } => {
                w.write_u8(crate::constant_pool::C_MULTINAME);
                w.write_u30(*name);
                w.write_u30(*ns_set);
            }
            Multiname::MultinameA { name, ns_set } => {
                w.write_u8(crate::constant_pool::C_MULTINAME_A);
                w.write_u30(*name);
                w.write_u30(*ns_set);
            }
            Multiname::MultinameL { ns_set } => {
                w.write_u8(crate::constant_pool::C_MULTINAME_L);
                w.write_u30(*ns_set);
            }
            Multiname::MultinameLA { ns_set } => {
                w.write_u8(crate::constant_pool::C_MULTINAME_LA);
                w.write_u30(*ns_set);
            }
            Multiname::TypeName { name, params } => {
                w.write_u8(crate::constant_pool::C_TYPE_NAME);
                w.write_u30(*name);
                w.write_u30(params.len() as u32);
                for p in params {
                    w.write_u30(*p);
                }
            }
        }
    }
}
