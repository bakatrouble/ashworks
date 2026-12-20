//! Split instance/static member tables (see
//! `member_data` for the merged harvest).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::chains::ChainsError;
use super::harvest::{catalog_from_swc, class_catalog_from_library_swf};
use super::member_data::{LibraryMember, LibraryMemberKind, MemberInfoMap, insert_library_member};
use super::member_merge::merge_member_info_maps;

/// Split member tables harvested from one `library.swf`: instance
/// traits, static (class) traits, direct supers and the dynamic
/// (unsealed) class set. This is the shape a semantic checker
/// needs: instance access resolves against `instance`, access
/// through the type name against `statics`, a missing member is
/// only an error on a sealed (non-dynamic) receiver (ASC
/// `AbcParser.java:781,836` marks a class dynamic exactly when
/// its ABC instance lacks the sealed flag, and
/// `ConstantEvaluator.java:555,810` reports undefined members
/// only on non-dynamic bases).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibraryMemberTables {
    /// Dotted class -> instance trait name -> declared member.
    pub instance: MemberInfoMap,
    /// Dotted class -> static trait name -> declared member.
    pub statics: MemberInfoMap,
    /// Dotted class -> dotted direct super (absent for roots).
    pub supers: HashMap<String, String>,
    /// Dotted names of dynamic (unsealed) classes.
    pub dynamic: HashSet<String>,
    /// Dotted class -> dotted direct interfaces in declaration
    /// order (absent when the class implements none).
    pub interfaces: HashMap<String, Vec<String>>,
    /// Dotted names whose ABC instance is flagged interface
    /// (`inst.is_interface`): lets consumers tell interfaces
    /// from classes (hover labels, completion receiver modes)
    /// without re-reading the ABC.
    pub interface_types: HashSet<String>,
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

/// Split instance/static member tables from one `library.swf`.
#[must_use]
pub fn member_tables_from_library_swf(swf_bytes: &[u8]) -> LibraryMemberTables {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    member_tables_from_catalog(&catalog)
}

pub(crate) fn member_tables_from_catalog(
    catalog: &ash_abc_core::catalog::ClassCatalog,
) -> LibraryMemberTables {
    let mut tables = LibraryMemberTables::default();
    for class in catalog.classes() {
        let Some(dotted) = &class.qname_swc else {
            continue;
        };
        if class.is_dynamic {
            tables.dynamic.insert(dotted.clone());
        }
        if class.is_interface {
            tables.interface_types.insert(dotted.clone());
        }
        if let Some(super_name) = &class.base_swc {
            tables
                .supers
                .entry(dotted.clone())
                .or_insert_with(|| super_name.clone());
        }
        if !class.interface_candidates.is_empty() {
            tables
                .interfaces
                .entry(dotted.clone())
                .or_insert_with(|| class.interface_candidates.clone());
        }
        for (local, member) in &class.instance_members {
            insert_library_member(
                &mut tables.instance,
                dotted,
                local.clone(),
                &to_library_member(member),
            );
        }
        for (local, member) in &class.static_members {
            insert_library_member(
                &mut tables.statics,
                dotted,
                local.clone(),
                &to_library_member(member),
            );
        }
    }
    tables
}

/// [`member_tables_from_library_swf`] over a `.swc` path.
pub fn member_tables_from_swc(path: &Path) -> Result<LibraryMemberTables, ChainsError> {
    Ok(member_tables_from_catalog(&*catalog_from_swc(path)?))
}

/// Merge `other` split tables into `tables` (first entry per
/// class/member wins, mirroring catalog precedence).
pub fn merge_member_tables(tables: &mut LibraryMemberTables, other: LibraryMemberTables) {
    merge_member_info_maps(&mut tables.instance, other.instance);
    merge_member_info_maps(&mut tables.statics, other.statics);
    for (class, sup) in other.supers {
        tables.supers.entry(class).or_insert(sup);
    }
    for (class, ifaces) in other.interfaces {
        tables.interfaces.entry(class).or_insert(ifaces);
    }
    tables.dynamic.extend(other.dynamic);
    tables.interface_types.extend(other.interface_types);
}
