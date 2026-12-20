//! Class-inheritance chains from compiled SWC libraries.
//!
//! Port of the `resolveInheritance` oracle the ASC backend reads through
//! the SWC context: `TypeValue.baseclass` links for `flash.*` (and any
//! other compiled) classes. The reference script-init/cinit dances open
//! one scope per base-class link (most-ancestral first, direct base
//! included), so the emitter needs the full chain, not just the direct
//! base the source text names.
//!
//! Entry: [`superclass_map_from_library_swf`] (raw `library.swf` bytes,
//! e.g. via [`crate::SwcArchive::library_bytes`]) and
//! [`superclass_map_from_swc`] (path convenience). Chains resolve with
//! [`chain_for`] (most-ancestral-first, direct base included) and
//! [`dotted_super`] (single hop).
//!
//! Since both maps project from the shared
//! [`ash_abc_core::catalog::ClassCatalog`].

use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::path::Path;

use super::harvest::{catalog_from_swc, class_catalog_from_library_swf};

/// Compile error surface for chain extraction (I/O, ZIP, SWF decode).
#[derive(Debug, thiserror::Error)]
pub enum ChainsError {
    /// The SWC file could not be opened or read.
    #[error("{0}")]
    Io(String),
    /// The SWC ZIP (or its `library.swf`) could not be decoded.
    #[error("{0}")]
    Archive(String),
    /// The embedded SWF/ABC payloads could not be decoded.
    #[error("{0}")]
    Swf(String),
}

/// `dotted class -> dotted super` over one `library.swf` image.
///
/// Names are dot-form (`flash.display.Sprite`); a class with no recorded
/// super (script-level `Object`, interfaces, `*` supers) is absent from
/// the map. Only `QName` instance/super names resolve (runtime names
/// never occur in compiled libraries); anything else is skipped, never
/// an error.
#[must_use]
pub fn superclass_map_from_library_swf(swf_bytes: &[u8]) -> HashMap<String, String> {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    superclass_map_from_catalog(&catalog)
}

#[must_use]
pub fn superclass_map_from_catalog(
    catalog: &ash_abc_core::catalog::ClassCatalog,
) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for class in catalog.classes() {
        if let (Some(name), Some(super_name)) = (&class.qname_swc, &class.base_swc) {
            map.insert(name.clone(), super_name.clone());
        }
    }
    map
}

/// Dotted names of the dynamic (unsealed) classes in one
/// `library.swf` image: an instance without the sealed flag
/// accepts dynamic properties (`ActionBlockEmitter.java:738-739`
/// sets `CLASS_FLAG_sealed` exactly when the class is not dynamic),
/// so member accesses on such receivers resolve over the scope
/// namespace set instead of a public QName. Interfaces are sealed
/// and never land here. Undecodable payloads yield an empty set.
#[must_use]
pub fn dynamic_classes_from_library_swf(swf_bytes: &[u8]) -> HashSet<String> {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    dynamic_classes_from_catalog(&catalog)
}

#[must_use]
pub fn dynamic_classes_from_catalog(
    catalog: &ash_abc_core::catalog::ClassCatalog,
) -> HashSet<String> {
    let mut set = HashSet::new();
    for class in catalog.classes() {
        if class.is_dynamic
            && let Some(name) = &class.qname_swc
        {
            set.insert(name.clone());
        }
    }
    set
}

/// [`dynamic_classes_from_library_swf`] over a `.swc` file path.
pub fn dynamic_classes_from_swc(path: &Path) -> Result<HashSet<String>, ChainsError> {
    Ok(dynamic_classes_from_catalog(&*catalog_from_swc(path)?))
}

/// [`superclass_map_from_library_swf`] over a `.swc` file path.
///
/// Missing files, missing `library.swf` entries and undecodable payloads
/// are errors (the caller decides whether an absent map is fatal).
pub fn superclass_map_from_swc(path: &Path) -> Result<HashMap<String, String>, ChainsError> {
    Ok(superclass_map_from_catalog(&*catalog_from_swc(path)?))
}

/// Merge `other` into `map` (first entry wins, mirroring catalog
/// precedence: playerglobal before framework libraries).
pub fn merge_superclass_maps<S: BuildHasher>(
    map: &mut HashMap<String, String, S>,
    other: HashMap<String, String, S>,
) {
    for (class, sup) in other {
        map.entry(class).or_insert(sup);
    }
}

/// Single hop: dotted super of a dotted class (`None` for unknown roots).
#[must_use]
pub fn dotted_super<S: BuildHasher>(
    map: &HashMap<String, String, S>,
    class: &str,
) -> Option<String> {
    map.get(class).cloned()
}

/// Full ancestor chain ending at `dotted_base`: most-ancestral-first,
/// `dotted_base` included. `None` when the base itself is unknown (the
/// emitter then falls back to its same-file walk).
///
/// The emitter composes this with its same-file prefix: for an app class
/// whose direct base resolves outside its own sources, the reference
/// `pushStaticScopesHelper` walk continues through the compiled
/// libraries, so the dance opens one scope per entry here (plus the
/// doubled direct-base resolution).
#[must_use]
pub fn ancestor_chain<S: BuildHasher>(
    map: &HashMap<String, String, S>,
    dotted_base: &str,
) -> Option<Vec<String>> {
    if !map.contains_key(dotted_base) {
        // `Object` (implicit or explicit root base) still opens its scope
        // slot in the chain accounting even though it has no super entry.
        if dotted_base == "Object" {
            return Some(vec!["Object".to_string()]);
        }
        return None;
    }
    let mut chain = vec![dotted_base.to_string()];
    let mut seen = std::collections::HashSet::from([dotted_base.to_string()]);
    let mut cursor = dotted_base.to_string();
    for _ in 0..256 {
        let Some(next) = map.get(&cursor).cloned() else {
            break;
        };
        if !seen.insert(next.clone()) {
            break;
        }
        chain.push(next.clone());
        if next == "Object" {
            break;
        }
        cursor = next;
    }
    chain.reverse();
    Some(chain)
}
