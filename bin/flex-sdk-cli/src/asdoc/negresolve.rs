//! Stage-gate resolution of deferred `NegativeUintLiteral`
//! candidates (recorded by `negarg`) against the parsed
//! documents: field slot types for assignments and callee
//! parameter types for call/new/super arguments, with a
//! loaded-SWC slot-type fallback for direct field
//! assignments (ABC tables carry no parameter types).

use std::collections::{HashMap, HashSet};

use flex_swc::LibraryMemberTables;

use crate::asdoc::model::{Document, Member, MemberKind, TypeDef};
use crate::asdoc::surface::{
    NegUintCallee, NegUintCandidate, NegUintKind, NegUintReceiver, Surface,
};

/// Parsed-document index for deferred `NegativeUintLiteral`
/// resolution: dotted type name and dotted package-member
/// name lookups over the extracted model.
struct DocIndex<'a> {
    types: HashMap<String, &'a TypeDef>,
    pkg_members: HashMap<String, &'a Member>,
}

fn dotted_name(def: &TypeDef) -> String {
    if def.package.is_empty() {
        def.name.clone()
    } else {
        format!("{}.{}", def.package, def.name)
    }
}

impl<'a> DocIndex<'a> {
    fn build(documents: &'a [Document]) -> Self {
        let mut index = DocIndex {
            types: HashMap::new(),
            pkg_members: HashMap::new(),
        };
        for document in documents {
            for package in &document.packages {
                for ty in &package.types {
                    index.types.insert(dotted_name(ty), ty);
                }
                for member in &package.members {
                    let key = if package.name.is_empty() {
                        member.name.clone()
                    } else {
                        format!("{}.{}", package.name, member.name)
                    };
                    index.pkg_members.insert(key, member);
                }
            }
        }
        index
    }
}

/// Find a member by name on `def`, walking parsed base types.
fn find_member<'a>(
    index: &DocIndex<'a>,
    def: &'a TypeDef,
    name: &str,
) -> Option<(&'a TypeDef, &'a Member)> {
    let mut current = def;
    let mut visited: HashSet<String> = HashSet::new();
    loop {
        if !visited.insert(dotted_name(current)) {
            return None;
        }
        if let Some(member) = current.members.iter().find(|m| m.name == name) {
            return Some((current, member));
        }
        let base = current.base.as_ref()?;
        current = crate::asdoc::resolve::candidates_for(&current.package, &current.imports, base)
            .into_iter()
            .find_map(|candidate| index.types.get(&candidate).copied())?;
    }
}

/// Starting type candidates for a receiver descriptor,
/// expanding `super` walks to the enclosing class's base.
fn expand_starts(index: &DocIndex<'_>, receiver: &NegUintReceiver) -> Vec<(String, usize)> {
    if let Some(owner) = &receiver.super_owner {
        let Some(def) = index.types.get(owner.as_str()).copied() else {
            return Vec::new();
        };
        let Some(base) = &def.base else {
            return Vec::new();
        };
        return crate::asdoc::resolve::candidates_for(&def.package, &def.imports, base)
            .into_iter()
            .map(|candidate| (candidate, 0))
            .collect();
    }
    receiver.starts.clone()
}

/// Resolve a receiver descriptor to its final member: walk
/// intermediary field types through parsed documents, then
/// look up the last segment (with inheritance).
fn resolve_receiver<'a>(
    index: &DocIndex<'a>,
    receiver: &NegUintReceiver,
) -> Option<(&'a TypeDef, &'a Member)> {
    'starts: for (candidate, consumed) in expand_starts(index, receiver) {
        let Some(mut def) = index.types.get(&candidate).copied() else {
            continue;
        };
        let Some(remaining) = receiver.segments.get(consumed..) else {
            continue;
        };
        if remaining.is_empty() {
            continue;
        }
        for segment in &remaining[..remaining.len() - 1] {
            let Some((owner_def, member)) = find_member(index, def, segment) else {
                continue 'starts;
            };
            let Some(ty) = member.ty.as_deref() else {
                continue 'starts;
            };
            let Some(next) =
                crate::asdoc::resolve::candidates_for(&owner_def.package, &owner_def.imports, ty)
                    .into_iter()
                    .find_map(|candidate| index.types.get(&candidate).copied())
            else {
                continue 'starts;
            };
            def = next;
        }
        if let Some(found) = find_member(index, def, &remaining[remaining.len() - 1]) {
            return Some(found);
        }
    }
    None
}

fn ctor_of(def: &TypeDef) -> Option<&Member> {
    def.members
        .iter()
        .find(|m| m.kind == MemberKind::Constructor)
        .or_else(|| {
            def.members
                .iter()
                .find(|m| m.kind == MemberKind::Method && m.name == def.name)
        })
}

fn param_is_uint(member: &Member, index: usize) -> bool {
    member.params.get(index).is_some_and(|param| {
        !param.rest
            && param
                .ty
                .as_deref()
                .is_some_and(crate::asdoc::lint::is_uint_token)
    })
}

fn member_ty_is_uint(member: &Member) -> bool {
    member
        .ty
        .as_deref()
        .is_some_and(crate::asdoc::lint::is_uint_token)
}

/// SWC fallback for direct field assignments: loaded ABC
/// tables carry slot types (but no parameter types), keyed by
/// dotted class with a supers chain.
fn swc_field_is_uint(tables: &LibraryMemberTables, receiver: &NegUintReceiver) -> bool {
    if receiver.super_owner.is_some() || receiver.segments.len() != 1 {
        return false;
    }
    let field = &receiver.segments[0];
    for (candidate, consumed) in &receiver.starts {
        if *consumed != 0 {
            continue;
        }
        for members in [&tables.instance, &tables.statics] {
            let mut current: &str = candidate;
            let mut visited: HashSet<&str> = HashSet::new();
            loop {
                if !visited.insert(current) {
                    break;
                }
                if let Some(member) = members.get(current).and_then(|m| m.get(field)) {
                    return member.kind == flex_swc::LibraryMemberKind::Field
                        && crate::asdoc::lint::is_uint_token(&member.return_type);
                }
                let Some(next) = tables.supers.get(current) else {
                    break;
                };
                current = next;
            }
        }
    }
    false
}

fn candidate_warns(
    index: &DocIndex<'_>,
    tables: &LibraryMemberTables,
    candidate: &NegUintCandidate,
) -> bool {
    match &candidate.kind {
        NegUintKind::Assign(receiver) => {
            if let Some((_, member)) = resolve_receiver(index, receiver) {
                return member.kind == MemberKind::Field && member_ty_is_uint(member);
            }
            // A bare name that is not an owner-class member may
            // bind a package-level variable instead.
            if receiver.segments.len() == 1 {
                let field = &receiver.segments[0];
                for (candidate, _) in expand_starts(index, receiver) {
                    let key = match candidate.rfind('.') {
                        Some(at) => format!("{}.{}", &candidate[..at], field),
                        None => field.clone(),
                    };
                    if let Some(member) = index.pkg_members.get(&key) {
                        return member.kind == MemberKind::Field && member_ty_is_uint(member);
                    }
                }
            }
            swc_field_is_uint(tables, receiver)
        }
        NegUintKind::AssignPkg(candidates, name) => candidates
            .iter()
            .find_map(|candidate| index.pkg_members.get(candidate))
            .is_some_and(|member| {
                member.kind == MemberKind::Field
                    && member.name == *name
                    && member_ty_is_uint(member)
            }),
        NegUintKind::Arg(callee, arg_index) => match callee {
            NegUintCallee::Receiver(receiver) => {
                resolve_receiver(index, receiver).is_some_and(|(_, member)| {
                    member.kind == MemberKind::Method && param_is_uint(member, *arg_index)
                })
            }
            NegUintCallee::Bare {
                owner,
                candidates,
                name,
            } => {
                if let Some(owner) = owner {
                    let receiver = NegUintReceiver {
                        starts: vec![(owner.clone(), 0)],
                        super_owner: None,
                        segments: vec![name.clone()],
                    };
                    if let Some((_, member)) = resolve_receiver(index, &receiver) {
                        return member.kind == MemberKind::Method
                            && param_is_uint(member, *arg_index);
                    }
                }
                candidates
                    .iter()
                    .find_map(|candidate| index.pkg_members.get(candidate))
                    .is_some_and(|member| param_is_uint(member, *arg_index))
            }
            NegUintCallee::Ctor(candidates) => candidates
                .iter()
                .find_map(|candidate| index.types.get(candidate))
                .and_then(|def| ctor_of(def))
                .is_some_and(|member| param_is_uint(member, *arg_index)),
            NegUintCallee::Super(owner) => {
                let Some(def) = index.types.get(owner.as_str()).copied() else {
                    return false;
                };
                let Some(base) = &def.base else {
                    return false;
                };
                crate::asdoc::resolve::candidates_for(&def.package, &def.imports, base)
                    .into_iter()
                    .find_map(|candidate| index.types.get(&candidate).copied())
                    .and_then(|base_def| ctor_of(base_def))
                    .is_some_and(|member| param_is_uint(member, *arg_index))
            }
        },
    }
}

/// Resolve every surface's deferred negative-uint candidates
/// against the parsed documents, appending matched warnings.
pub(crate) fn resolve_neg_uint(
    surfaces: &mut [&mut Surface],
    documents: &[Document],
    tables: &LibraryMemberTables,
) {
    let index = DocIndex::build(documents);
    for surface in surfaces.iter_mut() {
        let mut matched = Vec::new();
        for candidate in &surface.neg_uint {
            if candidate_warns(&index, tables, candidate) {
                matched.push((
                    candidate.offset,
                    crate::asdoc::lint::NEG_UINT_MSG.to_string(),
                ));
            }
        }
        surface.warnings.extend(matched);
    }
}
