//! Split instance/static member tables (see
//! `member_data` for the merged harvest).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::chains::{ChainsError, dotted_multiname};
use super::harvest::{each_abc, with_library_bytes};
use super::member_data::{
    MemberInfoMap, declared_member, insert_library_member, multiname_candidates,
};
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

/// Split instance/static member tables from one `library.swf`.
#[must_use]
pub fn member_tables_from_library_swf(swf_bytes: &[u8]) -> LibraryMemberTables {
    let mut tables = LibraryMemberTables::default();
    each_abc(swf_bytes, |abc| {
        let pool = &abc.constant_pool;
        for inst in &abc.instances {
            let Some(dotted) = dotted_multiname(pool, inst.name) else {
                continue;
            };
            if !inst.is_sealed {
                tables.dynamic.insert(dotted.clone());
            }
            if inst.is_interface {
                tables.interface_types.insert(dotted.clone());
            }
            if let Some(super_name) = dotted_multiname(pool, inst.super_name) {
                tables.supers.entry(dotted.clone()).or_insert(super_name);
            }
            if !inst.interfaces.is_empty() {
                // Interface lists use scope-set Multinames;
                // `multiname_candidates` expands each set to its
                // Package namespaces (the consumer filters to
                // candidates that actually declare the member).
                let ifaces: Vec<String> = inst
                    .interfaces
                    .iter()
                    .flat_map(|index| multiname_candidates(pool, *index))
                    .collect();
                if !ifaces.is_empty() {
                    tables.interfaces.entry(dotted.clone()).or_insert(ifaces);
                }
            }
            for trait_ref in &inst.traits {
                if let Some((local, member)) = declared_member(abc, pool, trait_ref) {
                    insert_library_member(&mut tables.instance, &dotted, local, &member);
                }
            }
        }
        // Static members live in the class's `traits` (cinit side); the
        // instance of the same index names the owning class.
        for (idx, class) in abc.classes.iter().enumerate() {
            let Some(inst) = abc.instances.get(idx) else {
                continue;
            };
            let Some(dotted) = dotted_multiname(pool, inst.name) else {
                continue;
            };
            for trait_ref in &class.traits {
                if let Some((local, member)) = declared_member(abc, pool, trait_ref) {
                    insert_library_member(&mut tables.statics, &dotted, local, &member);
                }
            }
        }
    });
    tables
}

/// [`member_tables_from_library_swf`] over a `.swc` path.
pub fn member_tables_from_swc(path: &Path) -> Result<LibraryMemberTables, ChainsError> {
    with_library_bytes(path, member_tables_from_library_swf)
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
