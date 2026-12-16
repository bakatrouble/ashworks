//! `@inheritDoc` resolution, mirroring `flex2.compiler.asdoc
//! .ClassTable` (`ClassTable.java:499-578,1598-1683`).
//!
//! Donor search: the source type's documented ancestors (transitive
//! `extends`/`implements`), sorted by colon fullname (Java
//! `ComparatorImpl` compares `QName.toString()`, `ASDocExtension
//! .java:303-309`). Interfaces are consulted in that sorted order;
//! class ancestors are remembered and the last one in sorted order
//! is consulted after no interface hit (`findInheritDoc`,
//! `ClassTable.java:499-547`). A donor member missing or carrying
//! no description or `@private` falls back to the paired accessor
//! for getters/setters (`getCommentForInherit`, `:551-585`).
//! `addToComment` (`:1598-1644`) appends/prepends the description,
//! fills missing trailing `@param` tags, sets a missing `@return`,
//! and the tag is removed once resolved (unresolved `@inheritDoc`
//! stays in the XML, as probed).

use std::collections::HashSet;

use flex_swc::write::javahash::java_string_cmp;

use crate::model::{DocComment, Document, Member, MemberKind, TypeDef, TypeKind};
use crate::resolve::{TypeMap, resolve_ref, type_map};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyKind {
    Class,
    Method,
    Getter,
    Setter,
    Field,
}

/// `KeyPair` equivalent (`type`, `name`, `isStatic`).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Key {
    kind: KeyKind,
    name: String,
    is_static: bool,
}

impl Key {
    fn class() -> Self {
        Self {
            kind: KeyKind::Class,
            name: String::new(),
            is_static: false,
        }
    }

    fn of_member(member: &Member) -> Self {
        let kind = match member.kind {
            MemberKind::Method | MemberKind::Constructor => KeyKind::Method,
            MemberKind::Getter => KeyKind::Getter,
            MemberKind::Setter => KeyKind::Setter,
            MemberKind::Field => KeyKind::Field,
        };
        Self {
            kind,
            name: member.name.clone(),
            is_static: member.is_static,
        }
    }

    /// `getCommentForInherit` accessor fallback: `KeyPair(name,
    /// GET/SET)` without the static flag.
    fn swapped_accessor(&self) -> Option<Self> {
        match self.kind {
            KeyKind::Getter => Some(Self {
                kind: KeyKind::Setter,
                name: self.name.clone(),
                is_static: false,
            }),
            KeyKind::Setter => Some(Self {
                kind: KeyKind::Getter,
                name: self.name.clone(),
                is_static: false,
            }),
            _ => None,
        }
    }
}

/// Snapshot of an inherited comment (`Object[]{desc, paramTags, returnTag}`).
struct Inherited {
    description: String,
    param_tags: Vec<String>,
    return_tag: Option<String>,
}

struct DonorEntry {
    doc: DocComment,
    private: bool,
}

impl DonorEntry {
    fn snapshot(&self) -> Inherited {
        Inherited {
            description: self.doc.description.clone(),
            param_tags: self
                .doc
                .tag_values("param")
                .into_iter()
                .map(str::to_string)
                .collect(),
            return_tag: self.doc.tag("return").map(str::to_string),
        }
    }
}

/// Resolve every `@inheritDoc` in the document to a fixed point.
pub fn resolve_all(doc: &mut Document) {
    // Each pass applies all resolvable tags (one per entry); tags whose
    // donors cannot be found remain untouched. Bail out once stable.
    for _ in 0..64 {
        let map = type_map(doc);
        let mut actions: Vec<Action> = Vec::new();
        for (pi, pkg) in doc.packages.iter().enumerate() {
            for (ti, ty) in pkg.types.iter().enumerate() {
                if ty.doc.has_tag("inheritDoc") {
                    let donor = find_inherit_doc(doc, &map, pi, ti, &Key::class(), 0);
                    if let Some(donor) = donor {
                        actions.push(Action::Type(pi, ti, donor));
                    }
                }
                for (mi, member) in ty.members.iter().enumerate() {
                    if member.doc.has_tag("inheritDoc") {
                        let key = Key::of_member(member);
                        if let Some(donor) = find_inherit_doc(doc, &map, pi, ti, &key, 0) {
                            actions.push(Action::Member(pi, ti, mi, donor));
                        }
                    }
                }
            }
        }
        if actions.is_empty() {
            break;
        }
        for action in actions {
            match action {
                Action::Type(pi, ti, donor) => {
                    let doc = &mut doc.packages[pi].types[ti].doc;
                    apply_inherit(doc, &donor);
                }
                Action::Member(pi, ti, mi, donor) => {
                    let doc = &mut doc.packages[pi].types[ti].members[mi].doc;
                    apply_inherit(doc, &donor);
                }
            }
        }
    }
}

enum Action {
    Type(usize, usize, Inherited),
    Member(usize, usize, usize, Inherited),
}

/// `findInheritDoc(key)`: search ancestors (interfaces in sorted
/// order, then the last-sorted class ancestor).
fn find_inherit_doc(
    doc: &Document,
    map: &TypeMap,
    pi: usize,
    ti: usize,
    key: &Key,
    depth: usize,
) -> Option<Inherited> {
    if depth > 32 {
        return None;
    }
    let mut base: Option<(usize, usize)> = None;
    for (api, ati) in sorted_ancestors(doc, map, pi, ti) {
        let ancestor = &doc.packages[api].types[ati];
        if ancestor.kind == TypeKind::Interface {
            if let Some(found) = comment_for_inherit(doc, map, api, ati, key, depth + 1) {
                return Some(found);
            }
        } else {
            base = Some((api, ati));
        }
    }
    if let Some((api, ati)) = base {
        return comment_for_inherit(doc, map, api, ati, key, depth + 1);
    }
    None
}

/// `getCommentForInherit(key)` on one donor type: direct member (or
/// class) comment, accessor-pair fallback, then the donor's own
/// inheritance search.
fn comment_for_inherit(
    doc: &Document,
    map: &TypeMap,
    pi: usize,
    ti: usize,
    key: &Key,
    depth: usize,
) -> Option<Inherited> {
    let donor = &doc.packages[pi].types[ti];
    let mut entry = lookup_entry(donor, key);
    let needs_fallback = entry
        .as_ref()
        .is_none_or(|e| e.doc.description.is_empty() || e.private);
    if needs_fallback && let Some(swapped) = key.swapped_accessor() {
        let replaced = lookup_entry(donor, &swapped);
        if replaced.is_some() {
            entry = replaced;
        }
    }
    if let Some(entry) = entry
        && !entry.private
    {
        // The donor's own pending `@inheritDoc` is resolved virtually
        // so chains (Sub -> Mid -> Base) work in one pass.
        let mut effective = entry.doc;
        if effective.has_tag("inheritDoc")
            && depth <= 32
            && let Some(inherited) = find_inherit_doc(doc, map, pi, ti, key, depth + 1)
        {
            apply_inherit(&mut effective, &inherited);
        }
        if key.kind == KeyKind::Class {
            return Some(Inherited {
                description: effective.description,
                param_tags: Vec::new(),
                return_tag: None,
            });
        }
        let entry = DonorEntry {
            doc: effective,
            private: false,
        };
        return Some(entry.snapshot());
    }
    if depth > 32 {
        return None;
    }
    find_inherit_doc(doc, map, pi, ti, key, depth + 1)
}

/// Look up a member/class comment entry on `donor` by `KeyPair`
/// (`type`, `name`, `isStatic` concatenation; `ClassTable.java:2050
/// -2068`).
fn lookup_entry(donor: &TypeDef, key: &Key) -> Option<DonorEntry> {
    if key.kind == KeyKind::Class {
        // For classes the class comment key is (source name, CLASS);
        // interface tables key theirs as INTERFACE, so a class-level
        // lookup against an interface yields null (reference quirk).
        return (donor.kind == TypeKind::Class).then(|| DonorEntry {
            private: donor.doc.is_private(),
            doc: donor.doc.clone(),
        });
    }
    let member = donor.members.iter().find(|member| {
        member.name == key.name
            && member.is_static == key.is_static
            && Key::of_member(member).kind == key.kind
    })?;
    Some(DonorEntry {
        doc: member.doc.clone(),
        private: member.doc.is_private(),
    })
}

/// Transitive documented ancestors, sorted by colon fullname
/// (`sinheritance` is a `TreeSet<QName>` sorted by `toString()`).
fn sorted_ancestors(doc: &Document, map: &TypeMap, pi: usize, ti: usize) -> Vec<(usize, usize)> {
    let mut result: Vec<(usize, usize)> = Vec::new();
    let mut seen: HashSet<(usize, usize)> = HashSet::new();
    seen.insert((pi, ti));
    let mut queue: Vec<(usize, usize)> = Vec::new();
    collect_parents(doc, map, pi, ti, &mut queue);
    let mut cursor = 0;
    while cursor < queue.len() {
        let (api, ati) = queue[cursor];
        cursor += 1;
        if !seen.insert((api, ati)) {
            continue;
        }
        result.push((api, ati));
        collect_parents(doc, map, api, ati, &mut queue);
    }
    result.sort_by(|a, b| {
        java_string_cmp(
            &doc.packages[a.0].types[a.1].fullname(),
            &doc.packages[b.0].types[b.1].fullname(),
        )
    });
    result
}

fn collect_parents(
    doc: &Document,
    map: &TypeMap,
    pi: usize,
    ti: usize,
    out: &mut Vec<(usize, usize)>,
) {
    let ty = &doc.packages[pi].types[ti];
    let names: Vec<&str> = ty
        .base
        .iter()
        .chain(ty.bases.iter())
        .chain(ty.interfaces.iter())
        .map(String::as_str)
        .collect();
    for raw in names {
        for token in crate::resolve::type_tokens(raw) {
            if let Some(hit) = resolve_ref(map, ty, &token) {
                out.push(hit);
            }
        }
    }
}

/// `CommentEntry.addToComment` + tag disable.
fn apply_inherit(doc: &mut DocComment, donor: &Inherited) {
    let before = doc
        .tag("inheritDoc")
        .is_some_and(|value| value.trim() == "before-description");
    if !donor.description.is_empty() {
        doc.description = match (doc.description.trim().is_empty(), before) {
            (true, _) => donor.description.clone(),
            (false, true) => format!("{} {}", donor.description, doc.description),
            (false, false) => format!("{} {}", doc.description, donor.description),
        };
    }
    let current_params: Vec<String> = doc
        .tag_values("param")
        .into_iter()
        .map(str::to_string)
        .collect();
    if donor.param_tags.len() > current_params.len() {
        for value in &donor.param_tags[current_params.len()..] {
            doc.tags.push(crate::model::DocTag {
                name: "param".to_string(),
                value: value.clone(),
            });
        }
    }
    if doc.tag("return").is_none()
        && let Some(value) = &donor.return_tag
    {
        doc.tags.push(crate::model::DocTag {
            name: "return".to_string(),
            value: value.clone(),
        });
    }
    doc.tags.retain(|tag| tag.name != "inheritDoc");
}
