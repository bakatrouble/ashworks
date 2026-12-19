//! Merged-pool index lookup (no insertion — the intern pass ran
//! first, in reference order).

use crate::constant_pool::{
    C_DECIMAL, C_DOUBLE, C_EXPLICIT_NS, C_FALSE, C_INTEGER, C_MULTINAME, C_MULTINAME_A,
    C_MULTINAME_L, C_MULTINAME_LA, C_NAMESPACE, C_NS_SET, C_NULL, C_PACKAGE_INTERNAL_NS,
    C_PACKAGE_NS, C_PRIVATE_NS, C_PROTECTED_NS, C_QNAME, C_QNAME_A, C_RTQNAME, C_RTQNAME_A,
    C_RTQNAME_L, C_RTQNAME_LA, C_STATIC_PROTECTED_NS, C_TRUE, C_TYPE_NAME, C_UINTEGER, C_UTF8,
    ConstantPool,
};

use super::MergeError;
use super::intern::Merger;
use super::parse::CpKind;
use super::pool::{MnKey, pool_string};

/// Look a merged pool index back up (no insertion — the intern pass ran
/// first, in reference order).
pub(crate) fn lookup_pool(
    merger: &Merger<'_>,
    file: usize,
    old: u32,
    kind: CpKind,
) -> Result<u32, MergeError> {
    let file_pool: &ConstantPool = &merger.files[file].pool;
    let pool = &merger.pool;
    if old == 0 {
        return Ok(0);
    }
    match kind {
        CpKind::Str => {
            let bytes = pool_string(file_pool, old)?.unwrap_or_default();
            pool.string_map
                .get(&bytes)
                .copied()
                .ok_or_else(|| MergeError::BadIndex(format!("merged string for old {old} missing")))
        }
        CpKind::Ns => ns_lookup(pool, file_pool, file, old),
        CpKind::Int => {
            let v = *file_pool
                .ints
                .get(old as usize)
                .ok_or_else(|| MergeError::BadIndex(format!("int {old} out of range")))?;
            pool.int_map
                .get(&v)
                .copied()
                .ok_or_else(|| MergeError::BadIndex(format!("merged int for old {old} missing")))
        }
        CpKind::Uint => {
            let v = *file_pool
                .uints
                .get(old as usize)
                .ok_or_else(|| MergeError::BadIndex(format!("uint {old} out of range")))?;
            pool.uint_map
                .get(&v)
                .copied()
                .ok_or_else(|| MergeError::BadIndex(format!("merged uint for old {old} missing")))
        }
        CpKind::Double => {
            let v = *file_pool
                .doubles
                .get(old as usize)
                .ok_or_else(|| MergeError::BadIndex(format!("double {old} out of range")))?;
            pool.double_map
                .get(&v)
                .copied()
                .ok_or_else(|| MergeError::BadIndex(format!("merged double for old {old} missing")))
        }
        CpKind::Decimal => {
            let v = file_pool
                .decimals
                .as_ref()
                .and_then(|d| d.get(old as usize))
                .copied()
                .ok_or_else(|| MergeError::BadIndex(format!("decimal {old} out of range")))?;
            pool.decimal_map.get(&v).copied().ok_or_else(|| {
                MergeError::BadIndex(format!("merged decimal for old {old} missing"))
            })
        }
        CpKind::Mn => {
            let mn = file_pool
                .multinames
                .get(old as usize)
                .cloned()
                .ok_or_else(|| MergeError::BadIndex(format!("multiname {old} out of range")))?;
            // Rebuild the key over merged sub-indices (same recursion as
            // interning, read-only).
            let key = rebuilt_key(merger, file, &mn)?;
            pool.mn_map.get(&key).copied().ok_or_else(|| {
                MergeError::BadIndex(format!("merged multiname for old {old} missing"))
            })
        }
    }
}

/// One namespace index: private namespaces resolve by occurrence
/// (`(file, old index)`), every other kind by `(kind, merged name index)`
/// — `ConstantPool.NS.equals`.
fn ns_lookup(
    merged: &super::pool::MergedPool,
    file_pool: &ConstantPool,
    file: usize,
    old: u32,
) -> Result<u32, MergeError> {
    if old == 0 {
        return Ok(0);
    }
    let (k, name) = *file_pool
        .namespaces
        .get(old as usize)
        .ok_or_else(|| MergeError::BadIndex(format!("ns {old} out of range")))?;
    if k == C_PRIVATE_NS {
        return merged
            .private_ns_map
            .get(&(file, old))
            .copied()
            .ok_or_else(|| {
                MergeError::BadIndex(format!("merged private namespace for old {old} missing"))
            });
    }
    let bytes = pool_string(file_pool, name)?.unwrap_or_default();
    let new_name =
        merged.string_map.get(&bytes).copied().ok_or_else(|| {
            MergeError::BadIndex(format!("merged string for ns name {name} missing"))
        })?;
    merged
        .ns_map
        .get(&(k, new_name))
        .copied()
        .ok_or_else(|| MergeError::BadIndex(format!("merged namespace for old {old} missing")))
}

fn sub_ns(merger: &Merger<'_>, file: usize, index: u32) -> Result<u32, MergeError> {
    ns_lookup(&merger.pool, &merger.files[file].pool, file, index)
}

fn sub_str(merger: &Merger<'_>, file: usize, index: u32) -> Result<u32, MergeError> {
    let pool = &merger.pool;
    let file_pool = &merger.files[file].pool;
    if index == 0 {
        return Ok(0);
    }
    let bytes = pool_string(file_pool, index)?.unwrap_or_default();
    pool.string_map
        .get(&bytes)
        .copied()
        .ok_or_else(|| MergeError::BadIndex(format!("merged string for old {index} missing")))
}

fn sub_nsset(merger: &Merger<'_>, file: usize, index: u32) -> Result<u32, MergeError> {
    let pool = &merger.pool;
    let file_pool = &merger.files[file].pool;
    if index == 0 {
        return Ok(0);
    }
    let set = file_pool
        .ns_sets
        .get(index as usize)
        .cloned()
        .ok_or_else(|| MergeError::BadIndex(format!("nsset {index} out of range")))?;
    let mut out = Vec::with_capacity(set.len());
    for ns in set {
        out.push(sub_ns(merger, file, ns)?);
    }
    pool.nsset_map
        .get(&out)
        .copied()
        .ok_or_else(|| MergeError::BadIndex(format!("merged nsset for old {index} missing")))
}

fn sub_mn(merger: &Merger<'_>, file: usize, index: u32) -> Result<u32, MergeError> {
    let pool = &merger.pool;
    let file_pool = &merger.files[file].pool;
    if index == 0 {
        return Ok(0);
    }
    let mn = file_pool
        .multinames
        .get(index as usize)
        .cloned()
        .ok_or_else(|| MergeError::BadIndex(format!("multiname {index} out of range")))?;
    let key = rebuilt_key(merger, file, &mn)?;
    pool.mn_map
        .get(&key)
        .copied()
        .ok_or_else(|| MergeError::BadIndex(format!("merged multiname for old {index} missing")))
}

fn rebuilt_key(
    merger: &Merger<'_>,
    file: usize,
    mn: &crate::constant_pool::Multiname,
) -> Result<MnKey, MergeError> {
    use crate::constant_pool::Multiname;
    Ok(match mn {
        Multiname::QName { ns, name } => MnKey(
            C_QNAME,
            vec![sub_ns(merger, file, *ns)?, sub_str(merger, file, *name)?],
        ),
        Multiname::QNameA { ns, name } => MnKey(
            C_QNAME_A,
            vec![sub_ns(merger, file, *ns)?, sub_str(merger, file, *name)?],
        ),
        Multiname::RTQName { name } => MnKey(C_RTQNAME, vec![sub_str(merger, file, *name)?]),
        Multiname::RTQNameA { name } => MnKey(C_RTQNAME_A, vec![sub_str(merger, file, *name)?]),
        Multiname::RTQNameL => MnKey(C_RTQNAME_L, Vec::new()),
        Multiname::RTQNameLA => MnKey(C_RTQNAME_LA, Vec::new()),
        Multiname::Multiname { name, ns_set } => MnKey(
            C_MULTINAME,
            vec![
                sub_str(merger, file, *name)?,
                sub_nsset(merger, file, *ns_set)?,
            ],
        ),
        Multiname::MultinameA { name, ns_set } => MnKey(
            C_MULTINAME_A,
            vec![
                sub_str(merger, file, *name)?,
                sub_nsset(merger, file, *ns_set)?,
            ],
        ),
        Multiname::MultinameL { ns_set } => {
            MnKey(C_MULTINAME_L, vec![sub_nsset(merger, file, *ns_set)?])
        }
        Multiname::MultinameLA { ns_set } => {
            MnKey(C_MULTINAME_LA, vec![sub_nsset(merger, file, *ns_set)?])
        }
        Multiname::TypeName { name, params } => {
            let mut v = vec![sub_mn(merger, file, *name)?];
            for p in params {
                v.push(sub_mn(merger, file, *p)?);
            }
            MnKey(C_TYPE_NAME, v)
        }
    })
}

pub(crate) fn merger_lookup_value(
    merger: &Merger<'_>,
    file: usize,
    value: u32,
    kind: u8,
) -> Result<u32, MergeError> {
    // `Encoder.slotTrait` / `methodInfo`: false/true/null/0 pass the
    // index straight through (no pool entry exists for them).
    if value == 0 || kind == 0 || kind == C_FALSE || kind == C_TRUE || kind == C_NULL {
        return Ok(value);
    }
    match kind {
        C_UTF8 => lookup_pool(merger, file, value, CpKind::Str),
        C_INTEGER => lookup_pool(merger, file, value, CpKind::Int),
        C_UINTEGER => lookup_pool(merger, file, value, CpKind::Uint),
        C_DOUBLE => lookup_pool(merger, file, value, CpKind::Double),
        C_DECIMAL => lookup_pool(merger, file, value, CpKind::Decimal),
        C_NAMESPACE
        | C_PRIVATE_NS
        | C_PACKAGE_NS
        | C_PACKAGE_INTERNAL_NS
        | C_PROTECTED_NS
        | C_EXPLICIT_NS
        | C_STATIC_PROTECTED_NS => lookup_pool(merger, file, value, CpKind::Ns),
        C_QNAME | C_QNAME_A | C_MULTINAME | C_MULTINAME_A | C_TYPE_NAME => {
            lookup_pool(merger, file, value, CpKind::Mn)
        }
        C_NS_SET => lookup_nsset(merger, file, value),
        other => Err(MergeError::Decode(format!(
            "bad trait-value kind 0x{other:02x}"
        ))),
    }
}

pub(crate) fn lookup_nsset(merger: &Merger<'_>, file: usize, old: u32) -> Result<u32, MergeError> {
    if old == 0 {
        return Ok(0);
    }
    let set = merger.files[file]
        .pool
        .ns_sets
        .get(old as usize)
        .cloned()
        .ok_or_else(|| MergeError::BadIndex(format!("nsset {old} out of range")))?;
    let mut out = Vec::with_capacity(set.len());
    for ns in set {
        out.push(lookup_pool(merger, file, ns, CpKind::Ns)?);
    }
    merger.nsset_map_get(&out)
}

impl Merger<'_> {
    pub(crate) fn nsset_map_get(&self, set: &[u32]) -> Result<u32, MergeError> {
        self.pool.nsset_map.get(set).copied().ok_or_else(|| {
            MergeError::BadIndex("merged nsset missing after intern pass".to_string())
        })
    }
}
