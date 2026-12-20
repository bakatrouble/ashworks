//! Per-type member-return harvest: declared method/getter return
//! base names and implemented-interface edges for every compiled
//! library type (classes and interfaces). Since these
//! project from the shared [`ash_abc_core::catalog::ClassCatalog`].

use std::collections::HashMap;
use std::path::Path;

use super::chains::ChainsError;
use super::harvest::{catalog_from_swc, class_catalog_from_library_swf};

/// Dotted type → member name → declared return base name (`"*"` untyped).
pub type MemberReturns = HashMap<String, HashMap<String, String>>;
/// Dotted class → implemented interface dotted names (candidates).
pub type ImplementsMap = HashMap<String, Vec<String>>;

/// One compiled-library member trait: declared type plus trait-name
/// namespace (kind byte `0x18` protected, `0x16` public, …).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryMember {
    /// Trait shape: method, getter, setter or field/const slot.
    pub kind: LibraryMemberKind,
    /// Declared return/slot type base name (`"*"` when untyped).
    pub return_type: String,
    /// Namespace URI of the trait name.
    pub namespace_uri: String,
    /// AVM2 namespace kind byte of the trait name.
    pub namespace_kind: u8,
    /// Whether the trait is marked `final`.
    pub is_final: bool,
    /// A complementary getter trait shares this member name
    /// (accessor pairs harvest as one entry; first trait wins
    /// the `kind` slot).
    pub also_getter: bool,
    /// A complementary setter trait shares this member name.
    pub also_setter: bool,
}

/// Insert one declared member into a per-class map, merging
/// complementary accessor traits (`get x` + `set x`) into the
/// first entry via the `also_*` flags.
pub(crate) fn insert_library_member(
    map: &mut MemberInfoMap,
    dotted: &str,
    local: String,
    member: &LibraryMember,
) {
    let entry = map
        .entry(dotted.to_string())
        .or_default()
        .entry(local)
        .or_insert_with(|| member.clone());
    match (entry.kind, member.kind) {
        (LibraryMemberKind::Getter, LibraryMemberKind::Setter) => entry.also_setter = true,
        (LibraryMemberKind::Setter, LibraryMemberKind::Getter) => entry.also_getter = true,
        _ => {}
    }
    entry.is_final = entry.is_final || member.is_final;
}

/// Dotted class → member name → declared member (instance and static).
pub type MemberInfoMap = HashMap<String, HashMap<String, LibraryMember>>;

/// Trait shape of a [`LibraryMember`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryMemberKind {
    Method,
    Getter,
    Setter,
    Field,
}

fn to_library_member(m: &ash_abc_core::catalog::CatalogLibraryMember) -> LibraryMember {
    LibraryMember {
        kind: match m.kind {
            ash_abc_core::catalog::LibraryMemberKindFact::Method => LibraryMemberKind::Method,
            ash_abc_core::catalog::LibraryMemberKindFact::Getter => LibraryMemberKind::Getter,
            ash_abc_core::catalog::LibraryMemberKindFact::Setter => LibraryMemberKind::Setter,
            ash_abc_core::catalog::LibraryMemberKindFact::Field => LibraryMemberKind::Field,
        },
        return_type: m.return_type.clone(),
        namespace_uri: m.namespace_uri.clone(),
        namespace_kind: m.namespace_kind,
        is_final: m.is_final,
        also_getter: m.also_getter,
        also_setter: m.also_setter,
    }
}

/// Per-class instance and static member data from one `library.swf`.
#[must_use]
pub fn member_info_from_library_swf(swf_bytes: &[u8]) -> MemberInfoMap {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    member_info_from_catalog(&catalog)
}

#[must_use]
pub fn member_info_from_catalog(catalog: &ash_abc_core::catalog::ClassCatalog) -> MemberInfoMap {
    let mut map: MemberInfoMap = HashMap::new();
    for class in catalog.classes() {
        let Some(dotted) = &class.qname_swc else {
            continue;
        };
        for (local, member) in &class.library_members {
            insert_library_member(&mut map, dotted, local.clone(), &to_library_member(member));
        }
    }
    map
}

/// [`member_info_from_library_swf`] over a `.swc` path.
pub fn member_info_from_swc(path: &Path) -> Result<MemberInfoMap, ChainsError> {
    Ok(member_info_from_catalog(&*catalog_from_swc(path)?))
}

/// Interface member/bases map from one `library.swf`: dotted interface
/// name → declared members and direct base interfaces.
#[must_use]
pub fn member_data_from_library_swf(swf_bytes: &[u8]) -> (MemberReturns, ImplementsMap) {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    member_data_from_catalog(&catalog)
}

#[must_use]
pub fn member_data_from_catalog(
    catalog: &ash_abc_core::catalog::ClassCatalog,
) -> (MemberReturns, ImplementsMap) {
    let mut returns: MemberReturns = HashMap::new();
    let mut implements: ImplementsMap = HashMap::new();
    for class in catalog.classes() {
        let Some(dotted) = &class.qname_swc else {
            continue;
        };
        for (local, ret) in &class.member_returns {
            returns
                .entry(dotted.clone())
                .or_default()
                .entry(local.clone())
                .or_insert_with(|| ret.clone());
        }
        if !class.is_interface {
            let mut ifaces: Vec<String> = Vec::new();
            for cand in &class.interface_candidates {
                if !ifaces.contains(cand) {
                    ifaces.push(cand.clone());
                }
            }
            if !ifaces.is_empty() {
                implements.entry(dotted.clone()).or_insert(ifaces);
            }
        }
    }
    (returns, implements)
}

/// [`member_data_from_library_swf`] over a `.swc` path.
pub fn member_data_from_swc(path: &Path) -> Result<(MemberReturns, ImplementsMap), ChainsError> {
    Ok(member_data_from_catalog(&*catalog_from_swc(path)?))
}

/// Single-pass implements+bases harvest from one `library.swf`
/// (mirrors ASC `TypeAnalyzer`, `Info.java:301-335`).
#[must_use]
pub fn implements_and_bases_from_library_swf(
    swf_bytes: &[u8],
) -> (ImplementsMap, HashMap<String, Vec<String>>) {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    implements_and_bases_from_catalog(&catalog)
}

#[must_use]
pub fn implements_and_bases_from_catalog(
    catalog: &ash_abc_core::catalog::ClassCatalog,
) -> (ImplementsMap, HashMap<String, Vec<String>>) {
    let mut implements: ImplementsMap = HashMap::new();
    let mut bases: HashMap<String, Vec<String>> = HashMap::new();
    for class in catalog.classes() {
        let Some(dotted) = &class.qname_swc else {
            continue;
        };
        let mut edges: Vec<String> = Vec::new();
        for cand in &class.interface_candidates {
            if !edges.contains(cand) {
                edges.push(cand.clone());
            }
        }
        if edges.is_empty() {
            continue;
        }
        if class.is_interface {
            bases.entry(dotted.clone()).or_insert(edges);
        } else {
            implements.entry(dotted.clone()).or_insert(edges);
        }
    }
    (implements, bases)
}

/// [`implements_and_bases_from_library_swf`] over a `.swc` path.
pub fn implements_and_bases_from_swc(
    path: &Path,
) -> Result<(ImplementsMap, HashMap<String, Vec<String>>), ChainsError> {
    Ok(implements_and_bases_from_catalog(&*catalog_from_swc(path)?))
}
