//! Local-unit prerequisites from the linked ABC (`AbcCompiler` fidelity).
//!
//! Java map: `AbcCompiler.parse1` runs the ASC `AbcParser` + evaluators
//! over every unit's ABC; each class's `InstanceInfo` (`extends` +
//! `implements`) populates `unit.inheritance` → `CULinkable` prerequisites.
//! The driver records a flat dependency list with no inheritance split, so
//! the split is recovered here by reading each class's superclass +
//! interface multinames out of the unit's OWN ABC (resolved to dotted
//! QNames; the caller folds them to `:` presentation).
//!
//! Reads go through the unified [`ash_abc_core::model`] decoder;
//! anything undecodable yields no names (conservative: fewer `pre`
//! edges, never a crash).

use ash_abc_core::constant_pool::ConstantPool;
use ash_abc_core::model::MultinameIdx;

/// Superclass + interface QNames (dotted) for every class in one unit ABC.
///
/// `super == 0` (implicit) resolves to `Object`, matching the reference
/// (`NameUtil`'s `<pre id="Object" />`). Sorted and deduped. Empty when the
/// ABC has no classes or fails to decode.
#[must_use]
pub fn unit_inheritance(abc: &[u8]) -> Vec<String> {
    let Ok(file) = ash_abc_core::model::decode(abc) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for inst in &file.instances {
        // Per-class declaration order is superclass then interfaces, but
        // the reference lists them reversed (interfaces in reverse
        // declaration order, superclass last: `[ISWFContext,
        // IFlexModuleFactory, SystemManager]`). Collect per class, then
        // append reversed.
        let mut class_inheritance = Vec::new();
        if inst.super_name.is_zero() {
            class_inheritance.push("Object".to_string());
        } else if let Some(qname) = resolve_multiname(&file.pool, inst.super_name) {
            class_inheritance.push(qname);
        }
        for iface in &inst.interfaces {
            if let Some(qname) = resolve_multiname(&file.pool, *iface) {
                class_inheritance.push(qname);
            }
        }
        out.extend(class_inheritance.into_iter().rev());
        if out.len() > 1024 {
            break;
        }
    }
    out.dedup();
    out
}

/// Resolve a constant-pool multiname to a dotted QName (`pkg.Class`,
/// top-level `Class`). Package-namespace names prefix; other namespaces
/// (private/protected) resolve bare. Runtime multinames (`RTQName`,
/// `MultinameL`, ...) need a frame and resolve to nothing here.
fn resolve_multiname(pool: &ConstantPool, index: MultinameIdx) -> Option<String> {
    let multiname = pool.multinames.get(index.get())?;
    let (ns, name) = match multiname {
        ash_abc_core::Multiname::QName { ns, name }
        | ash_abc_core::Multiname::QNameA { ns, name } => (*ns, *name),
        ash_abc_core::Multiname::Multiname { name, ns_set }
        | ash_abc_core::Multiname::MultinameA { name, ns_set } => {
            let set = pool.ns_sets.get(*ns_set as usize)?;
            let ns = *set.first()?;
            (ns, *name)
        }
        ash_abc_core::Multiname::TypeName { name, .. } => {
            return resolve_multiname(pool, MultinameIdx(*name));
        }
        _ => return None,
    };
    let name = pool.get_string(name as usize).and_then(Result::ok)?;
    if name.is_empty() {
        return None;
    }
    let namespace = pool.namespaces.get(ns as usize).copied()?;
    // Namespace tuple is `(kind, name_index)`.
    let ns_name = pool
        .get_string(namespace.1 as usize)
        .and_then(Result::ok)
        .unwrap_or("");
    if ns_name.is_empty() {
        Some(name.to_string())
    } else {
        Some(format!("{ns_name}.{name}"))
    }
}

/// Every type reference carried by one ABC image, as dotted QNames.
///
/// This is the `AbcCompiler` per-use surface the reference report reflects:
/// where the driver records import specs (`flash.display.*`) or package
/// guesses, the ABC constant pool records the qualified names the code
/// actually referenced (`flash.display.Sprite`). Package-namespace QNames
/// resolve dotted; empty-namespace top-level names resolve bare (`Object`,
/// `Error`, `trace`); private/protected/runtime multinames resolve to
/// nothing here (same rules as [`resolve_multiname`]).
///
/// Callers keep only names the link resolves (linked defs, externs,
/// resource-bundle ids) — private member junk (`clickHandler`) never
/// resolves and is dropped there. Sorted and deduped. Empty when the ABC
/// fails to decode.
///
/// Bound: constant-pool multinames only (no method-body walk beyond what
/// the pool already records); capped well above any real pool.
#[must_use]
pub fn abc_reference_names(abc: &[u8]) -> Vec<String> {
    let Ok(file) = ash_abc_core::model::decode(abc) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for index in 1..file.pool.multinames.len() {
        if let Some(name) = resolve_multiname(
            &file.pool,
            MultinameIdx(u32::try_from(index).unwrap_or(u32::MAX)),
        ) {
            out.push(name);
        }
        if out.len() > 8192 {
            break;
        }
    }
    out.sort();
    out.dedup();
    out
}
