//! `-import <file>.abc` name harvest (`AbcParser.parseAbc`,
//! `Compiler.java:99-105`): decoded script traits register
//! top-level names (functions, vars, consts, classes) and every
//! instance registers as a type, so the main program resolves
//! imported names exactly like `-import <file>.as` sources.
//! Multiname-to-package conversion mirrors the compiler-core
//! ABC table (`resolve/abc_parse.rs`): QName package + name,
//! namespace-set first packaged member, empty package = bare.

use std::collections::HashSet;

use ash_abc_core::constant_pool::ConstantPool;

use crate::registration::DefSite;

/// Names harvested from one imported `.abc` image.
#[derive(Clone, Default)]
pub struct AbcHarvest {
    /// Script-level trait names (callable/loadable from main).
    pub names: HashSet<String>,
    /// Short class names (annotation types / `new` targets).
    pub types: HashSet<String>,
    /// Definition sites for the resolver pool (no base refs:
    /// ABC internal bases are not re-reported, matching the
    /// reference's per-program registration of imported ABCs).
    pub sites: Vec<DefSite>,
}

/// Harvest names/types/sites from one `.abc` byte image.
/// Undecodable images yield an empty harvest (the `#1111`
/// validation in `parse_imports` already reported them).
#[must_use]
pub fn harvest(bytes: &[u8]) -> AbcHarvest {
    let Ok(abc) = ash_abc_core::structured::decode_abc(bytes) else {
        return AbcHarvest::default();
    };
    let mut out = AbcHarvest::default();
    for instance in &abc.instances {
        if let Some((package, short)) = qualified_parts(&abc.pool, instance.name) {
            out.types.insert(short.clone());
            out.sites.push(DefSite::external(&package, &short));
        }
    }
    for script in &abc.scripts {
        for tr in &script.traits {
            match tr.tag() {
                // class trait: the instance name is the type
                // (sites already seeded from every instance).
                4 => {
                    let index = tr.type_or_target as usize;
                    if let Some(instance) = abc.instances.get(index)
                        && let Some((_, short)) = qualified_parts(&abc.pool, instance.name)
                    {
                        out.types.insert(short.clone());
                        out.names.insert(short);
                    }
                }
                // slot / method / getter / setter / function / const.
                0 | 1 | 2 | 3 | 5 | 6 => {
                    if let Some(name) = bare_name(&abc.pool, tr.name) {
                        out.names.insert(name);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

fn pool_str(pool: &ConstantPool, index: u32) -> Option<String> {
    pool.get_string(index as usize)
        .and_then(Result::ok)
        .map(ToString::to_string)
}

/// Package string of a namespace index (any non-private flavor).
fn namespace_package(pool: &ConstantPool, index: u32) -> Option<String> {
    let (kind, name) = pool.namespaces.get(index as usize).copied()?;
    if kind == ash_abc_core::constant_pool::C_PRIVATE_NS {
        return None;
    }
    pool_str(pool, name)
}

/// `(package, short name)` of a multiname index.
fn qualified_parts(pool: &ConstantPool, index: u32) -> Option<(String, String)> {
    use ash_abc_core::constant_pool::Multiname;
    match pool.multinames.get(index as usize)? {
        Multiname::QName { ns, name } | Multiname::QNameA { ns, name } => {
            let package = namespace_package(pool, *ns)?;
            Some((package, pool_str(pool, *name)?))
        }
        Multiname::Multiname { name, ns_set } | Multiname::MultinameA { name, ns_set } => {
            let short = pool_str(pool, *name)?;
            let set = pool.ns_sets.get(*ns_set as usize)?;
            for ns in set {
                if let Some(package) = namespace_package(pool, *ns)
                    && !package.is_empty()
                {
                    return Some((package, short));
                }
            }
            Some((String::new(), short))
        }
        Multiname::TypeName { name, .. } => qualified_parts(pool, *name),
        _ => None,
    }
}

/// Bare member name of a multiname index (qualifier ignored).
fn bare_name(pool: &ConstantPool, index: u32) -> Option<String> {
    use ash_abc_core::constant_pool::Multiname;
    match pool.multinames.get(index as usize)? {
        Multiname::QName { name, .. }
        | Multiname::QNameA { name, .. }
        | Multiname::Multiname { name, .. }
        | Multiname::MultinameA { name, .. }
        | Multiname::RTQName { name }
        | Multiname::RTQNameA { name } => pool_str(pool, *name),
        Multiname::TypeName { name, .. } => bare_name(pool, *name),
        _ => None,
    }
}
