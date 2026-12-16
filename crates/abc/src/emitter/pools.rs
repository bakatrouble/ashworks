//! Constant-pool builder: dedup tables with 1-based indices, matching the ABC file layout.

use crate::constant_pool::{C_NAMESPACE, C_PACKAGE_NS, ConstantPool, Multiname};
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Constant-pool builder (dedup, 1-based like the file layout)
// ---------------------------------------------------------------------------

pub(super) struct PoolBuilder {
    pub(super) ints: Vec<i32>,
    pub(super) uints: Vec<u32>,
    pub(super) doubles: Vec<u64>,
    pub(super) decimals: Vec<[u8; 16]>,
    pub(super) strings: Vec<Vec<u8>>,
    pub(super) namespaces: Vec<(u8, u32)>,
    pub(super) ns_sets: Vec<Vec<u32>>,
    pub(super) multinames: Vec<Multiname>,
    pub(super) int_map: HashMap<i32, u32>,
    pub(super) uint_map: HashMap<u32, u32>,
    pub(super) double_map: HashMap<u64, u32>,
    pub(super) decimal_map: HashMap<[u8; 16], u32>,
    pub(super) string_map: HashMap<Vec<u8>, u32>,
}

impl PoolBuilder {
    pub(super) fn new() -> Self {
        Self {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: vec![[0u8; 16]],
            strings: vec![Vec::new()],
            namespaces: vec![(0, 0)],
            ns_sets: vec![Vec::new()],
            multinames: vec![Multiname::QName { ns: 0, name: 0 }],
            int_map: HashMap::new(),
            uint_map: HashMap::new(),
            double_map: HashMap::new(),
            decimal_map: HashMap::new(),
            string_map: HashMap::new(),
        }
    }

    pub(super) fn intern_string_bytes(&mut self, b: &[u8]) -> u32 {
        // Index 0 is the reserved dummy; every string — including `""` —
        // is a real entry. The reference interns the empty debug leftover
        // (`cinit`/`script-init` records) at its first record, and empty
        // namespace URIs reference that same entry.
        self.intern_nonempty_bytes(b)
    }

    pub(super) fn intern_nonempty_bytes(&mut self, b: &[u8]) -> u32 {
        if let Some(&i) = self.string_map.get(b) {
            return i;
        }
        let i = self.strings.len() as u32;
        self.strings.push(b.to_vec());
        self.string_map.insert(b.to_vec(), i);
        i
    }

    /// Ensure a real `""` pool entry exists (the reference carries one for
    /// the cinit/script-init `debug_name` residue). Dedupes: only the first
    /// record adds the entry. Callers pass `Some("")` debug names through
    /// [`Emitter::record_method`], which funnels here via [`PoolBuilder::string`].
    pub(super) fn intern_empty_residue(&mut self) -> u32 {
        self.string("")
    }

    pub(super) fn string(&mut self, s: &str) -> u32 {
        self.intern_string_bytes(s.as_bytes())
    }

    pub(super) fn int(&mut self, v: i32) -> u32 {
        if let Some(&i) = self.int_map.get(&v) {
            return i;
        }
        let i = self.ints.len() as u32;
        self.ints.push(v);
        self.int_map.insert(v, i);
        i
    }

    pub(super) fn uint(&mut self, v: u32) -> u32 {
        if let Some(&i) = self.uint_map.get(&v) {
            return i;
        }
        let i = self.uints.len() as u32;
        self.uints.push(v);
        self.uint_map.insert(v, i);
        i
    }

    pub(super) fn double_bits(&mut self, bits: u64) -> u32 {
        if let Some(&i) = self.double_map.get(&bits) {
            return i;
        }
        let i = self.doubles.len() as u32;
        self.doubles.push(bits);
        self.double_map.insert(bits, i);
        i
    }

    /// Intern one decimal128 entry by exact bytes (Java
    /// `addDecimalConstant` dedups by `ByteList` equality).
    pub(super) fn decimal(&mut self, rep: [u8; 16]) -> u32 {
        if let Some(&i) = self.decimal_map.get(&rep) {
            return i;
        }
        let i = self.decimals.len() as u32;
        self.decimals.push(rep);
        self.decimal_map.insert(rep, i);
        i
    }

    pub(super) fn namespace(&mut self, kind: u8, name: u32) -> u32 {
        for (i, &(k, n)) in self.namespaces.iter().enumerate().skip(1) {
            if k == kind && n == name {
                return i as u32;
            }
        }
        let i = self.namespaces.len() as u32;
        self.namespaces.push((kind, name));
        i
    }

    pub(super) fn ns_set(&mut self, set: &[u32]) -> u32 {
        // ASC `makeNamespaceSet` collects into a `TreeSet`: stored
        // order is ascending namespace index, deduped.
        let mut sorted: Vec<u32> = set.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        for (i, s) in self.ns_sets.iter().enumerate().skip(1) {
            if s.as_slice() == sorted.as_slice() {
                return i as u32;
            }
        }
        let i = self.ns_sets.len() as u32;
        self.ns_sets.push(sorted);
        i
    }

    pub(super) fn multiname(&mut self, mn: Multiname) -> u32 {
        for (i, m) in self.multinames.iter().enumerate().skip(1) {
            if *m == mn {
                return i as u32;
            }
        }
        let i = self.multinames.len() as u32;
        self.multinames.push(mn);
        i
    }

    /// The `public` (`PackageNamespace("")`) namespace.
    pub(super) fn public_ns(&mut self) -> u32 {
        let empty = self.string("");
        self.namespace(C_PACKAGE_NS, empty)
    }

    pub(super) fn package_ns(&mut self, uri: &str) -> u32 {
        if uri.is_empty() {
            return self.public_ns();
        }
        let s = self.string(uri);
        self.namespace(C_PACKAGE_NS, s)
    }

    pub(super) fn qname(&mut self, ns: u32, name: &str) -> u32 {
        let n = self.string(name);
        self.multiname(Multiname::QName { ns, name: n })
    }

    /// Package `QName` with the reference `FindProperty`/`GetProperty`
    /// interning order: the name string first, then the namespace URI
    /// (`addNamespace` runs after the name in
    /// `ActionBlockEmitter.FindProperty`). The class-record super path
    /// (`addClassName`) stays namespace-first via [`PoolBuilder::qname`];
    /// both dedup to the same entry once interned.
    pub(super) fn qname_name_first(&mut self, uri: &str, name: &str) -> u32 {
        let n = self.string(name);
        let pns = self.package_ns(uri);
        self.multiname(Multiname::QName { ns: pns, name: n })
    }

    /// Plain-`Namespace(uri)` QName with the same name-first interning
    /// order as [`PoolBuilder::qname_name_first`]: the reference emits
    /// this kind for a hand-built `NamespaceValue` whose package flag
    /// was never set (`ActionBlockEmitter.addNamespace` default
    /// branch, `ActionBlockEmitter.java:583-605`).
    pub(super) fn qname_plain_ns_name_first(&mut self, uri: &str, name: &str) -> u32 {
        let n = self.string(name);
        let s = self.string(uri);
        let ns = self.namespace(C_NAMESPACE, s);
        self.multiname(Multiname::QName { ns, name: n })
    }

    pub(super) fn qname_public(&mut self, name: &str) -> u32 {
        let ns = self.public_ns();
        self.qname(ns, name)
    }

    /// Non-dummy entry count across all pools.
    pub(super) fn entry_count(&self) -> usize {
        let nz = |n: usize| n.saturating_sub(1);
        nz(self.ints.len())
            + nz(self.uints.len())
            + nz(self.doubles.len())
            + nz(self.decimals.len())
            + nz(self.strings.len())
            + nz(self.namespaces.len())
            + nz(self.ns_sets.len())
            + nz(self.multinames.len())
    }

    pub(super) fn finish(self) -> ConstantPool {
        ConstantPool {
            ints: self.ints,
            uints: self.uints,
            doubles: self.doubles,
            // The decimal section exists only when a decimal
            // literal was interned (file minor becomes 17 then;
            // see `Emitter::finish`).
            decimals: (self.decimals.len() > 1).then_some(self.decimals),
            strings: self.strings,
            namespaces: self.namespaces,
            ns_sets: self.ns_sets,
            multinames: self.multinames,
        }
    }
}

/// Split a dotted qualified name into `(package_uri, short)`.
pub(crate) fn split_dotted(dotted: &str) -> (&str, &str) {
    match dotted.rfind('.') {
        Some(i) => (&dotted[..i], &dotted[i + 1..]),
        None => ("", dotted),
    }
}
