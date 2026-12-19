//! Reference-order intern pass (mirrors the `PostLink.merge` section
//! loops: methods of every file, metadata, instances, classes, scripts,
//! bodies).

use std::collections::HashSet;

use crate::constant_pool::{
    C_DECIMAL, C_DOUBLE, C_EXPLICIT_NS, C_FALSE, C_INTEGER, C_MULTINAME, C_MULTINAME_A,
    C_NAMESPACE, C_NS_SET, C_NULL, C_PACKAGE_INTERNAL_NS, C_PACKAGE_NS, C_PRIVATE_NS,
    C_PROTECTED_NS, C_QNAME, C_QNAME_A, C_STATIC_PROTECTED_NS, C_TRUE, C_TYPE_NAME, C_UINTEGER,
    C_UTF8, Multiname,
};

use super::MergeError;
use super::NS_KINDS;
use super::operands::visit_code_operands;
use super::pool::{MergedPool, pool_string};
use crate::model;
use model::Trait as TraitRec;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MetaOut {
    pub(crate) name: u32,
    pub(crate) keys: Vec<u32>,
    pub(crate) values: Vec<u32>,
}

/// The merger: per-file decoded inputs plus the merged pool and remap tables.
pub(crate) struct Merger<'a> {
    pub(crate) files: Vec<model::Abc>,
    pub(crate) debug: bool,
    /// Encoder peephole on (`MergeOptions::peephole`).
    pub(crate) peephole: bool,
    pub(crate) keep_metadata: &'a HashSet<String>,
    pub(crate) pool: MergedPool,
    /// Per file: kept metadata old-k → new index (0-based, like
    /// `ByteArrayPool2`; `None` = stripped).
    pub(crate) meta_map: Vec<Vec<Option<u32>>>,
    /// Kept metadata in first-reference order (`ByteArrayPool2` insertion:
    /// metadata pass, file by file).
    pub(crate) kept_metadata: Vec<MetaOut>,
    pub(crate) method_base: Vec<u32>,
    pub(crate) class_base: Vec<u32>,
}

impl<'a> Merger<'a> {
    pub(crate) fn new(
        files: Vec<model::Abc>,
        debug: bool,
        peephole: bool,
        keep_metadata: &'a HashSet<String>,
        method_base: Vec<u32>,
        class_base: Vec<u32>,
    ) -> Self {
        Self {
            files,
            debug,
            peephole,
            keep_metadata,
            pool: MergedPool::new(),
            meta_map: Vec::new(),
            kept_metadata: Vec::new(),
            method_base,
            class_base,
        }
    }

    pub(crate) fn intern_string_ref(&mut self, file: usize, index: u32) -> Result<u32, MergeError> {
        match pool_string(&self.files[file].pool, index)? {
            None => Ok(0),
            Some(bytes) => Ok(self.pool.intern_string(&bytes)),
        }
    }

    pub(crate) fn intern_ns_ref(&mut self, file: usize, index: u32) -> Result<u32, MergeError> {
        if index == 0 {
            return Ok(0);
        }
        let (kind, name) = *self.files[file]
            .pool
            .namespaces
            .get(index as usize)
            .ok_or_else(|| MergeError::BadIndex(format!("namespace {index} out of range")))?;
        if !NS_KINDS.contains(&kind) {
            return Err(MergeError::Decode(format!(
                "bad namespace kind 0x{kind:02x}"
            )));
        }
        // `IndexHistory.disableDebuggingInfo` zeroes private names; either
        // way private entries are occurrence-keyed (`NS.equals` identity).
        if kind == C_PRIVATE_NS {
            let new_name = if self.debug {
                self.intern_string_ref(file, name)?
            } else {
                0
            };
            return Ok(self.pool.intern_private_ns(file, index, new_name));
        }
        let new_name = self.intern_string_ref(file, name)?;
        Ok(self.pool.intern_ns_raw(kind, new_name))
    }

    pub(crate) fn intern_nsset_ref(&mut self, file: usize, index: u32) -> Result<u32, MergeError> {
        if index == 0 {
            return Ok(0);
        }
        let set = self.files[file]
            .pool
            .ns_sets
            .get(index as usize)
            .cloned()
            .ok_or_else(|| MergeError::BadIndex(format!("nsset {index} out of range")))?;
        // Pre-intern in source-index order; merged set keeps stored order.
        let sorted: std::collections::BTreeSet<u32> = set.iter().copied().collect();
        sorted
            .iter()
            .try_for_each(|&ns| self.intern_ns_ref(file, ns).map(|_| ()))?;
        let mut out = Vec::with_capacity(set.len());
        for ns in set {
            out.push(self.intern_ns_ref(file, ns)?);
        }
        Ok(self.pool.intern_nsset_raw(out))
    }

    pub(crate) fn intern_mn_ref(&mut self, file: usize, index: u32) -> Result<u32, MergeError> {
        if index == 0 {
            return Ok(0);
        }
        let mn = self.files[file]
            .pool
            .multinames
            .get(index as usize)
            .cloned()
            .ok_or_else(|| MergeError::BadIndex(format!("multiname {index} out of range")))?;
        let rebuilt = match mn {
            Multiname::QName { ns, name } => Multiname::QName {
                ns: self.intern_ns_ref(file, ns)?,
                name: self.intern_string_ref(file, name)?,
            },
            Multiname::QNameA { ns, name } => Multiname::QNameA {
                ns: self.intern_ns_ref(file, ns)?,
                name: self.intern_string_ref(file, name)?,
            },
            Multiname::RTQName { name } => Multiname::RTQName {
                name: self.intern_string_ref(file, name)?,
            },
            Multiname::RTQNameA { name } => Multiname::RTQNameA {
                name: self.intern_string_ref(file, name)?,
            },
            Multiname::RTQNameL => Multiname::RTQNameL,
            Multiname::RTQNameLA => Multiname::RTQNameLA,
            Multiname::Multiname { name, ns_set } => Multiname::Multiname {
                name: self.intern_string_ref(file, name)?,
                ns_set: self.intern_nsset_ref(file, ns_set)?,
            },
            Multiname::MultinameA { name, ns_set } => Multiname::MultinameA {
                name: self.intern_string_ref(file, name)?,
                ns_set: self.intern_nsset_ref(file, ns_set)?,
            },
            Multiname::MultinameL { ns_set } => Multiname::MultinameL {
                ns_set: self.intern_nsset_ref(file, ns_set)?,
            },
            Multiname::MultinameLA { ns_set } => Multiname::MultinameLA {
                ns_set: self.intern_nsset_ref(file, ns_set)?,
            },
            Multiname::TypeName { name, params } => {
                let new_name = self.intern_mn_ref(file, name)?;
                let mut new_params = Vec::with_capacity(params.len());
                for p in params {
                    new_params.push(self.intern_mn_ref(file, p)?);
                }
                Multiname::TypeName {
                    name: new_name,
                    params: new_params,
                }
            }
        };
        Ok(self.pool.intern_mn_raw(rebuilt))
    }

    /// Remap one optional/default value by its value kind (mirrors the
    /// `methodInfo`/`slotTrait` kind switches in `Encoder`).
    pub(crate) fn intern_value(
        &mut self,
        file: usize,
        value: u32,
        kind: u8,
    ) -> Result<u32, MergeError> {
        if value == 0 || kind == 0 || kind == C_FALSE || kind == C_TRUE || kind == C_NULL {
            // `Encoder`: false/true/null/0 pass the index straight through.
            return Ok(value);
        }
        let pool = &self.files[file].pool;
        match kind {
            C_UTF8 => self.intern_string_ref(file, value),
            C_INTEGER => {
                let v = *pool
                    .ints
                    .get(value as usize)
                    .ok_or_else(|| MergeError::BadIndex(format!("int {value} out of range")))?;
                Ok(self.pool.intern_int(v))
            }
            C_UINTEGER => {
                let v = *pool
                    .uints
                    .get(value as usize)
                    .ok_or_else(|| MergeError::BadIndex(format!("uint {value} out of range")))?;
                Ok(self.pool.intern_uint(v))
            }
            C_DOUBLE => {
                let v = *pool
                    .doubles
                    .get(value as usize)
                    .ok_or_else(|| MergeError::BadIndex(format!("double {value} out of range")))?;
                Ok(self.pool.intern_double(v))
            }
            C_DECIMAL => {
                let v = pool
                    .decimals
                    .as_ref()
                    .and_then(|d| d.get(value as usize))
                    .copied()
                    .ok_or_else(|| MergeError::BadIndex(format!("decimal {value} out of range")))?;
                Ok(self.pool.intern_decimal(v))
            }
            C_NAMESPACE
            | C_PRIVATE_NS
            | C_PACKAGE_NS
            | C_PACKAGE_INTERNAL_NS
            | C_PROTECTED_NS
            | C_EXPLICIT_NS
            | C_STATIC_PROTECTED_NS => self.intern_ns_ref(file, value),
            C_QNAME | C_QNAME_A | C_MULTINAME | C_MULTINAME_A | C_TYPE_NAME => {
                self.intern_mn_ref(file, value)
            }
            C_NS_SET => self.intern_nsset_ref(file, value),
            other => Err(MergeError::Decode(format!(
                "bad default-value kind 0x{other:02x}"
            ))),
        }
    }

    fn metadata_kept(&self, file: usize, name: u32) -> Result<bool, MergeError> {
        let bytes = pool_string(&self.files[file].pool, name)?.unwrap_or_default();
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| MergeError::Decode("metadata name is not UTF-8".to_string()))?;
        Ok(self.keep_metadata.contains(text))
    }

    /// Visit one trait's pool references in `Encoder` visit order.
    fn visit_trait(&mut self, file: usize, t: &TraitRec) -> Result<(), MergeError> {
        self.intern_mn_ref(file, t.name.raw())?;
        match t.kind & 0x0f {
            0x00 | 0x06 => {
                self.intern_mn_ref(file, t.target)?;
                if t.value.index != 0 {
                    self.intern_value(file, t.value.index, t.value.kind)?;
                }
            }
            // 0x01/0x02/0x03/0x05: method ref (shifted at emit, no pool).
            // 0x04: class ref (shifted at emit, no pool).
            0x01..=0x05 => {}
            tag => return Err(MergeError::Decode(format!("bad trait tag {tag}"))),
        }
        Ok(())
    }

    fn intern_methods(&mut self) -> Result<(), MergeError> {
        let n = self.files.len();
        for file in 0..n {
            for m in 0..self.files[file].methods.len() {
                let method = self.files[file].methods[m].clone();
                self.intern_mn_ref(file, method.return_type.raw())?;
                for &p in &method.params.clone() {
                    self.intern_mn_ref(file, p.raw())?;
                }
                if self.debug {
                    self.intern_string_ref(file, method.name.raw())?;
                }
                for value_ref in &method.optional.clone() {
                    self.intern_value(file, value_ref.index, value_ref.kind)?;
                }
                if self.debug && method.flags & super::METHOD_HAS_PARAM_NAMES != 0 {
                    // NB: Java writes `returnType` here — mirrored exactly.
                    self.intern_string_ref(file, self.files[file].methods[m].return_type.raw())?;
                }
            }
        }
        Ok(())
    }

    fn intern_metadata(&mut self) -> Result<(), MergeError> {
        let n = self.files.len();
        for file in 0..n {
            let mut map = Vec::with_capacity(self.files[file].metadata.len());
            for meta in 0..self.files[file].metadata.len() {
                let entry = self.files[file].metadata[meta].clone();
                if !self.metadata_kept(file, entry.name.raw())? {
                    map.push(None);
                    continue;
                }
                let name = self.intern_string_ref(file, entry.name.raw())?;
                let mut keys = Vec::with_capacity(entry.keys.len());
                for &k in &entry.keys.clone() {
                    keys.push(self.intern_string_ref(file, k.raw())?);
                }
                let mut values = Vec::with_capacity(entry.values.len());
                for &v in &entry.values.clone() {
                    values.push(self.intern_string_ref(file, v.raw())?);
                }
                // `ByteArrayPool2` dedups identical entries across files.
                let merged = MetaOut { name, keys, values };
                let hit = self.kept_metadata.iter().position(|m| *m == merged);
                let new_index = hit.unwrap_or_else(|| {
                    self.kept_metadata.push(merged);
                    self.kept_metadata.len() - 1
                }) as u32;
                map.push(Some(new_index));
            }
            self.meta_map.push(map);
        }
        Ok(())
    }

    fn intern_instances(&mut self) -> Result<(), MergeError> {
        let n = self.files.len();
        for file in 0..n {
            for inst in 0..self.files[file].instances.len() {
                let instance = self.files[file].instances[inst].clone();
                self.intern_mn_ref(file, instance.name.raw())?;
                self.intern_mn_ref(file, instance.super_name.raw())?;
                if instance.has_protected_ns {
                    self.intern_ns_ref(file, instance.protected_ns.raw())?;
                }
                for &i in &instance.interfaces.clone() {
                    self.intern_mn_ref(file, i.raw())?;
                }
                for t in self.files[file].instances[inst].traits.clone() {
                    self.visit_trait(file, &t)?;
                }
            }
        }
        Ok(())
    }

    fn intern_classes(&mut self) -> Result<(), MergeError> {
        let n = self.files.len();
        for file in 0..n {
            for class in 0..self.files[file].classes.len() {
                for t in self.files[file].classes[class].traits.clone() {
                    self.visit_trait(file, &t)?;
                }
            }
        }
        Ok(())
    }

    fn intern_scripts(&mut self) -> Result<(), MergeError> {
        let n = self.files.len();
        for file in 0..n {
            for script in 0..self.files[file].scripts.len() {
                for t in self.files[file].scripts[script].traits.clone() {
                    self.visit_trait(file, &t)?;
                }
            }
        }
        Ok(())
    }

    fn intern_bodies(&mut self) -> Result<(), MergeError> {
        let n = self.files.len();
        for file in 0..n {
            for body in 0..self.files[file].bodies.len() {
                let b = &self.files[file].bodies[body];
                let (code, exceptions) = (b.code.clone(), b.exceptions.clone());
                visit_code_operands(self, file, &code)?;
                for ex in &exceptions {
                    self.intern_mn_ref(file, ex.type_name.raw())?;
                    if !ex.variable_name.is_zero() {
                        self.intern_mn_ref(file, ex.variable_name.raw())?;
                    }
                }
                for t in self.files[file].bodies[body].traits.clone() {
                    self.visit_trait(file, &t)?;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn intern_all(&mut self) -> Result<(), MergeError> {
        self.intern_methods()?;
        self.intern_metadata()?;
        self.intern_instances()?;
        self.intern_classes()?;
        self.intern_scripts()?;
        self.intern_bodies()?;
        Ok(())
    }
}
