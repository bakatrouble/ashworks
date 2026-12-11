//! Merged-pool index lookup (no insertion — the intern pass ran
//! first, in reference order).

use crate::constant_pool::{
    ConstantPool, C_DECIMAL, C_DOUBLE, C_EXPLICIT_NS, C_FALSE, C_INTEGER, C_MULTINAME,
    C_MULTINAME_A, C_MULTINAME_L, C_MULTINAME_LA, C_NAMESPACE, C_NS_SET, C_NULL,
    C_PACKAGE_INTERNAL_NS, C_PACKAGE_NS, C_PRIVATE_NS, C_PROTECTED_NS, C_QNAME, C_QNAME_A,
    C_RTQNAME, C_RTQNAME_A, C_RTQNAME_L, C_RTQNAME_LA, C_STATIC_PROTECTED_NS, C_TRUE, C_TYPE_NAME,
    C_UINTEGER, C_UTF8,
};

use super::intern::Merger;
use super::parse::CpKind;
use super::pool::{pool_string, MnKey};
use super::MergeError;

/// Look a merged pool index back up (no insertion — the intern pass ran
/// first, in reference order).
pub(crate) fn lookup_pool(
    merged: &super::pool::MergedPool,
    file_pool: &ConstantPool,
    old: u32,
    kind: CpKind,
    debug: bool,
) -> Result<u32, MergeError> {
    if old == 0 {
        return Ok(0);
    }
    match kind {
        CpKind::Str => {
            let bytes = pool_string(file_pool, old)?.unwrap_or_default();
            merged
                .string_map
                .get(&bytes)
                .copied()
                .ok_or_else(|| MergeError::BadIndex(format!("merged string for old {old} missing")))
        }
        CpKind::Ns => {
            let (k, name) = *file_pool
                .namespaces
                .get(old as usize)
                .ok_or_else(|| MergeError::BadIndex(format!("ns {old} out of range")))?;
            let new_name = if !debug && k == C_PRIVATE_NS {
                0
            } else {
                let bytes = pool_string(file_pool, name)?.unwrap_or_default();
                merged.string_map.get(&bytes).copied().ok_or_else(|| {
                    MergeError::BadIndex(format!("merged string for ns name {name} missing"))
                })?
            };
            merged.ns_map.get(&(k, new_name)).copied().ok_or_else(|| {
                MergeError::BadIndex(format!("merged namespace for old {old} missing"))
            })
        }
        CpKind::Int => {
            let v = *file_pool
                .ints
                .get(old as usize)
                .ok_or_else(|| MergeError::BadIndex(format!("int {old} out of range")))?;
            merged
                .int_map
                .get(&v)
                .copied()
                .ok_or_else(|| MergeError::BadIndex(format!("merged int for old {old} missing")))
        }
        CpKind::Uint => {
            let v = *file_pool
                .uints
                .get(old as usize)
                .ok_or_else(|| MergeError::BadIndex(format!("uint {old} out of range")))?;
            merged
                .uint_map
                .get(&v)
                .copied()
                .ok_or_else(|| MergeError::BadIndex(format!("merged uint for old {old} missing")))
        }
        CpKind::Double => {
            let v = *file_pool
                .doubles
                .get(old as usize)
                .ok_or_else(|| MergeError::BadIndex(format!("double {old} out of range")))?;
            merged
                .double_map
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
            merged.decimal_map.get(&v).copied().ok_or_else(|| {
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
            let key = rebuilt_key(merged, file_pool, &mn, debug)?;
            merged.mn_map.get(&key).copied().ok_or_else(|| {
                MergeError::BadIndex(format!("merged multiname for old {old} missing"))
            })
        }
    }
}

fn sub_ns(
    merged: &super::pool::MergedPool,
    file_pool: &ConstantPool,
    index: u32,
    debug: bool,
) -> Result<u32, MergeError> {
    if index == 0 {
        return Ok(0);
    }
    let (k, name) = *file_pool
        .namespaces
        .get(index as usize)
        .ok_or_else(|| MergeError::BadIndex(format!("ns {index} out of range")))?;
    let new_name = if !debug && k == C_PRIVATE_NS {
        0
    } else {
        let bytes = pool_string(file_pool, name)?.unwrap_or_default();
        merged.string_map.get(&bytes).copied().ok_or_else(|| {
            MergeError::BadIndex(format!("merged string for ns name {name} missing"))
        })?
    };
    merged
        .ns_map
        .get(&(k, new_name))
        .copied()
        .ok_or_else(|| MergeError::BadIndex(format!("merged namespace for old {index} missing")))
}

fn sub_str(
    merged: &super::pool::MergedPool,
    file_pool: &ConstantPool,
    index: u32,
) -> Result<u32, MergeError> {
    if index == 0 {
        return Ok(0);
    }
    let bytes = pool_string(file_pool, index)?.unwrap_or_default();
    merged
        .string_map
        .get(&bytes)
        .copied()
        .ok_or_else(|| MergeError::BadIndex(format!("merged string for old {index} missing")))
}

fn sub_nsset(
    merged: &super::pool::MergedPool,
    file_pool: &ConstantPool,
    index: u32,
    debug: bool,
) -> Result<u32, MergeError> {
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
        out.push(sub_ns(merged, file_pool, ns, debug)?);
    }
    merged
        .nsset_map
        .get(&out)
        .copied()
        .ok_or_else(|| MergeError::BadIndex(format!("merged nsset for old {index} missing")))
}

fn sub_mn(
    merged: &super::pool::MergedPool,
    file_pool: &ConstantPool,
    index: u32,
    debug: bool,
) -> Result<u32, MergeError> {
    if index == 0 {
        return Ok(0);
    }
    let mn = file_pool
        .multinames
        .get(index as usize)
        .cloned()
        .ok_or_else(|| MergeError::BadIndex(format!("multiname {index} out of range")))?;
    let key = rebuilt_key(merged, file_pool, &mn, debug)?;
    merged
        .mn_map
        .get(&key)
        .copied()
        .ok_or_else(|| MergeError::BadIndex(format!("merged multiname for old {index} missing")))
}

fn rebuilt_key(
    merged: &super::pool::MergedPool,
    file_pool: &ConstantPool,
    mn: &crate::constant_pool::Multiname,
    debug: bool,
) -> Result<MnKey, MergeError> {
    use crate::constant_pool::Multiname;
    Ok(match mn {
        Multiname::QName { ns, name } => MnKey(
            C_QNAME,
            vec![
                sub_ns(merged, file_pool, *ns, debug)?,
                sub_str(merged, file_pool, *name)?,
            ],
        ),
        Multiname::QNameA { ns, name } => MnKey(
            C_QNAME_A,
            vec![
                sub_ns(merged, file_pool, *ns, debug)?,
                sub_str(merged, file_pool, *name)?,
            ],
        ),
        Multiname::RTQName { name } => MnKey(C_RTQNAME, vec![sub_str(merged, file_pool, *name)?]),
        Multiname::RTQNameA { name } => {
            MnKey(C_RTQNAME_A, vec![sub_str(merged, file_pool, *name)?])
        }
        Multiname::RTQNameL => MnKey(C_RTQNAME_L, Vec::new()),
        Multiname::RTQNameLA => MnKey(C_RTQNAME_LA, Vec::new()),
        Multiname::Multiname { name, ns_set } => MnKey(
            C_MULTINAME,
            vec![
                sub_str(merged, file_pool, *name)?,
                sub_nsset(merged, file_pool, *ns_set, debug)?,
            ],
        ),
        Multiname::MultinameA { name, ns_set } => MnKey(
            C_MULTINAME_A,
            vec![
                sub_str(merged, file_pool, *name)?,
                sub_nsset(merged, file_pool, *ns_set, debug)?,
            ],
        ),
        Multiname::MultinameL { ns_set } => MnKey(
            C_MULTINAME_L,
            vec![sub_nsset(merged, file_pool, *ns_set, debug)?],
        ),
        Multiname::MultinameLA { ns_set } => MnKey(
            C_MULTINAME_LA,
            vec![sub_nsset(merged, file_pool, *ns_set, debug)?],
        ),
        Multiname::TypeName { name, params } => {
            let mut v = vec![sub_mn(merged, file_pool, *name, debug)?];
            for p in params {
                v.push(sub_mn(merged, file_pool, *p, debug)?);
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
    let pool = &merger.files[file].pool;
    match kind {
        C_UTF8 => lookup_pool(&merger.pool, pool, value, CpKind::Str, merger.debug),
        C_INTEGER => lookup_pool(&merger.pool, pool, value, CpKind::Int, merger.debug),
        C_UINTEGER => lookup_pool(&merger.pool, pool, value, CpKind::Uint, merger.debug),
        C_DOUBLE => lookup_pool(&merger.pool, pool, value, CpKind::Double, merger.debug),
        C_DECIMAL => lookup_pool(&merger.pool, pool, value, CpKind::Decimal, merger.debug),
        C_NAMESPACE
        | C_PRIVATE_NS
        | C_PACKAGE_NS
        | C_PACKAGE_INTERNAL_NS
        | C_PROTECTED_NS
        | C_EXPLICIT_NS
        | C_STATIC_PROTECTED_NS => lookup_pool(&merger.pool, pool, value, CpKind::Ns, merger.debug),
        C_QNAME | C_QNAME_A | C_MULTINAME | C_MULTINAME_A | C_TYPE_NAME => {
            lookup_pool(&merger.pool, pool, value, CpKind::Mn, merger.debug)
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
        out.push(lookup_pool(
            &merger.pool,
            &merger.files[file].pool,
            ns,
            CpKind::Ns,
            merger.debug,
        )?);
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
