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
//! Only the `instances` section is parsed (via [`abc::AbcFile`] section
//! bounds); methods/metadata/classes/scripts/bodies are skipped exactly
//! like the reference walk, and trait lists are skipped with the same
//! field rules as `abc`'s own walker. Anything undecodable yields no
//! names (conservative: fewer `pre` edges, never a crash).

use abc::{ConstantPool, Multiname};

/// Superclass + interface QNames (dotted) for every class in one unit ABC.
///
/// `super == 0` (implicit) resolves to `Object`, matching the reference
/// (`NameUtil`'s `<pre id="Object" />`). Sorted and deduped. Empty when the
/// ABC has no classes or fails to decode.
#[must_use]
pub fn unit_inheritance(abc: &[u8]) -> Vec<String> {
    let Ok(file) = abc::AbcFile::decode(abc) else {
        return Vec::new();
    };
    let Some((_, start, end)) = file
        .sections
        .iter()
        .find(|(name, _, _)| name == "instances")
        .cloned()
    else {
        return Vec::new();
    };
    let Some(section) = file.tail.get(start..end) else {
        return Vec::new();
    };
    let mut reader = abc::reader::Reader::new(section);
    let mut out = Vec::new();
    if parse_instances(&mut reader, &file.pool, &mut out).is_err() {
        return Vec::new();
    }
    out.dedup();
    out
}

fn parse_instances(
    reader: &mut abc::reader::Reader<'_>,
    pool: &ConstantPool,
    out: &mut Vec<String>,
) -> Result<(), abc::reader::Error> {
    // NOTE: `AbcFile.sections` starts each section after its `u30` count
    // (`walk_counted` records the start post-count), and the instances
    // section holds exactly `class_count` entries with no leading count.
    while reader.remaining() > 0 {
        // Per-class declaration order is superclass then interfaces, but
        // the reference lists them reversed (interfaces in reverse
        // declaration order, superclass last: `[ISWFContext,
        // IFlexModuleFactory, SystemManager]`). Collect per class, then
        // append reversed.
        let mut class_inheritance = Vec::new();
        let _name = reader.read_u30()?;
        let sup = reader.read_u30()?;
        if sup == 0 {
            class_inheritance.push("Object".to_string());
        } else if let Some(qname) = resolve_multiname(pool, sup as usize) {
            class_inheritance.push(qname);
        }
        let flags = reader.read_u8()?;
        if flags & 0x08 != 0 {
            reader.read_u30()?; // protected namespace
        }
        let interfaces = reader.read_u30()?;
        for _ in 0..interfaces {
            let interface = reader.read_u30()?;
            if let Some(qname) = resolve_multiname(pool, interface as usize) {
                class_inheritance.push(qname);
            }
        }
        reader.read_u30()?; // iinit index
        skip_traits(reader)?;
        out.extend(class_inheritance.into_iter().rev());
        if out.len() > 1024 {
            break;
        }
    }
    Ok(())
}

/// Skip one trait list with the same field rules as `abc`'s own walker
/// (`walk_traits`): `name`, `kind` byte, tag-shaped payload, optional
/// metadata refs.
fn skip_traits(reader: &mut abc::reader::Reader<'_>) -> Result<(), abc::reader::Error> {
    let count = reader.read_u30()?;
    for _ in 0..count {
        reader.read_u30()?; // name index
        let kind = reader.read_u8()?;
        match kind & 0x0f {
            0x00 | 0x06 => {
                reader.skip_entries(2)?;
                if reader.read_u30()? != 0 {
                    reader.read_u8()?;
                }
            }
            0x01..=0x05 => {
                reader.skip_entries(2)?;
            }
            tag => {
                return Err(abc::reader::Error::InvalidData(format!(
                    "bad trait tag {tag}"
                )));
            }
        }
        if (kind >> 4) & 0x04 != 0 {
            let n = reader.read_u30()?;
            reader.skip_entries(n)?;
        }
    }
    Ok(())
}

/// Resolve a constant-pool multiname to a dotted QName (`pkg.Class`,
/// top-level `Class`). Package-namespace names prefix; other namespaces
/// (private/protected) resolve bare. Runtime multinames (`RTQName`,
/// `MultinameL`, ...) need a frame and resolve to nothing here.
fn resolve_multiname(pool: &ConstantPool, index: usize) -> Option<String> {
    let multiname = pool.multinames.get(index)?;
    let (ns, name) = match multiname {
        Multiname::QName { ns, name } | Multiname::QNameA { ns, name } => (*ns, *name),
        Multiname::Multiname { name, ns_set } | Multiname::MultinameA { name, ns_set } => {
            let set = pool.ns_sets.get(*ns_set as usize)?;
            let ns = *set.first()?;
            (ns, *name)
        }
        Multiname::TypeName { name, .. } => {
            return resolve_multiname(pool, *name as usize);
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
    let Ok(file) = abc::AbcFile::decode(abc) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for index in 1..file.pool.multinames.len() {
        if let Some(name) = resolve_multiname(&file.pool, index) {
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
