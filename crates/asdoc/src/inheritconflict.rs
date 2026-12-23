//! Stage-gate resolution of inherited definition conflicts:
//! member declarations recorded during the walk are checked
//! against base-class member tables (parsed documents first,
//! then loaded SWC split tables with their interfaces, then
//! ASC-context builtin tables), applying the reference
//! `FlowAnalyzer` inheritance rules (`FlowAnalyzer.java:
//! 3434-3448` var bindings, `:3770-3870` function definitions;
//! texts `ErrorConstants.java`).
//!
//! Boundary (probed): bases resolve only through parsed
//! documents and SWCs actually loaded; an unresolved base
//! makes the chain open and the declaration stays silent
//! (the port does not auto-load flexlib framework SWCs).
//! Static members never conflict across inheritance (they
//! hide); private base members are invisible; internal base
//! members are visible only within their package.

use std::collections::{HashMap, HashSet};

use ash_swc::{LibraryMemberKind, LibraryMemberTables};

use crate::builtins::BuiltinType;
use crate::inheritmatrix::{Found, FoundAccess, FoundKind, Lookup, check_decl, sort_conflict_refs};
use crate::memberdecl::{DeclKind, MemberDecl};
use crate::model::{Access, Document, MemberKind as ModelKind, TypeDef};
use crate::resolve::candidates_for;
use crate::surface::Surface;
use crate::universe::{MemberInfo, MemberKind as UniverseKind};

pub(crate) struct Index<'a> {
    parsed: HashMap<String, &'a TypeDef>,
    tables: &'a LibraryMemberTables,
    builtins: &'a HashMap<String, BuiltinType>,
}

fn dotted_of(def: &TypeDef) -> String {
    if def.package.is_empty() {
        def.name.clone()
    } else {
        format!("{}.{}", def.package, def.name)
    }
}

pub(crate) fn colon_form(dotted: &str) -> String {
    match dotted.rsplit_once('.') {
        Some((pkg, leaf)) => format!("{pkg}:{leaf}"),
        None => dotted.to_string(),
    }
}

/// One base candidate's outcome in the level-wise walk.
enum CandidateOutcome {
    Found(Found),
    /// Resolved; continue with these next-level candidates
    /// (the flag upgrades the walk to multi-branch).
    Next(Vec<String>, bool),
    /// Resolved to a root (`Object`); no next level.
    Resolved,
    /// Unresolvable candidate.
    Open,
}

impl<'a> Index<'a> {
    fn build(
        documents: &'a [Document],
        tables: &'a LibraryMemberTables,
        builtins: &'a HashMap<String, BuiltinType>,
    ) -> Self {
        let mut parsed = HashMap::new();
        for document in documents {
            for package in &document.packages {
                for ty in &package.types {
                    parsed.insert(dotted_of(ty), ty);
                }
            }
        }
        Index {
            parsed,
            tables,
            builtins,
        }
    }

    /// Direct base candidates for a parsed type (interface
    /// owners extend several; classes extend one, defaulting
    /// to `Object`).
    fn parsed_bases(def: &TypeDef) -> Vec<String> {
        if !def.bases.is_empty() {
            let mut out = Vec::new();
            for base in &def.bases {
                out.extend(candidates_for(&def.package, &def.imports, base));
            }
            return out;
        }
        match &def.base {
            Some(base) => candidates_for(&def.package, &def.imports, base),
            None => vec!["Object".to_string()],
        }
    }

    fn swc_access(uri: &str, kind: u8) -> Option<FoundAccess> {
        match kind {
            0x05 => None,
            0x17 => Some(FoundAccess::Internal),
            0x18 | 0x1a => Some(FoundAccess::Protected),
            0x08 | 0x19 => Some(FoundAccess::Custom(uri.to_string())),
            _ => Some(FoundAccess::Public),
        }
    }

    fn search_parsed(def: &'a TypeDef, decl: &MemberDecl, owner_pkg: &str) -> Option<Found> {
        let mut kinds = Vec::new();
        for member in &def.members {
            if member.name != decl.name || member.is_static != decl.is_static {
                continue;
            }
            let access = match &member.access {
                Access::Private => continue,
                Access::Internal => {
                    if def.package != owner_pkg {
                        continue;
                    }
                    FoundAccess::Internal
                }
                Access::Public => FoundAccess::Public,
                Access::Protected => FoundAccess::Protected,
                Access::Namespace(name) => FoundAccess::Custom(name.clone()),
            };
            let kind = match member.kind {
                ModelKind::Field => {
                    if member.is_const {
                        DeclKind::Const
                    } else {
                        DeclKind::Var
                    }
                }
                ModelKind::Method | ModelKind::Constructor => DeclKind::Method,
                ModelKind::Getter => DeclKind::Getter,
                ModelKind::Setter => DeclKind::Setter,
            };
            kinds.push(FoundKind {
                kind,
                is_final: member.is_final,
                access,
            });
        }
        if kinds.is_empty() {
            None
        } else {
            Some(Found {
                owner: dotted_of(def),
                kinds,
            })
        }
    }

    fn search_swc(&self, candidate: &str, decl: &MemberDecl, owner_pkg: &str) -> Option<Found> {
        let member = self.tables.instance.get(candidate)?.get(&decl.name)?;
        let access = Self::swc_access(&member.namespace_uri, member.namespace_kind)?;
        if access == FoundAccess::Internal && member.namespace_uri != owner_pkg {
            return None;
        }
        let kind = match member.kind {
            LibraryMemberKind::Field => DeclKind::Var,
            LibraryMemberKind::Method => DeclKind::Method,
            LibraryMemberKind::Getter => DeclKind::Getter,
            LibraryMemberKind::Setter => DeclKind::Setter,
        };
        let mut kinds = vec![FoundKind {
            kind,
            is_final: member.is_final,
            access: access.clone(),
        }];
        if member.also_getter {
            kinds.push(FoundKind {
                kind: DeclKind::Getter,
                is_final: member.is_final,
                access: access.clone(),
            });
        }
        if member.also_setter {
            kinds.push(FoundKind {
                kind: DeclKind::Setter,
                is_final: member.is_final,
                access,
            });
        }
        Some(Found {
            owner: candidate.to_string(),
            kinds,
        })
    }

    fn search_builtin(&self, candidate: &str, decl: &MemberDecl) -> Option<Found> {
        let info: &MemberInfo = self.builtins.get(candidate)?.instance.get(&decl.name)?;
        if info.is_private {
            return None;
        }
        let kind = match info.kind {
            UniverseKind::Field => DeclKind::Var,
            UniverseKind::Method => DeclKind::Method,
            UniverseKind::Getter => DeclKind::Getter,
            UniverseKind::Setter => DeclKind::Setter,
        };
        Some(Found {
            owner: candidate.to_string(),
            kinds: vec![FoundKind {
                kind,
                is_final: false,
                access: FoundAccess::Public,
            }],
        })
    }

    fn step_candidate(
        &self,
        candidate: &str,
        decl: &MemberDecl,
        owner_pkg: &str,
    ) -> CandidateOutcome {
        if let Some(def) = self.parsed.get(candidate) {
            if let Some(found) = Self::search_parsed(def, decl, owner_pkg) {
                return CandidateOutcome::Found(found);
            }
            return CandidateOutcome::Next(
                Self::parsed_bases(def),
                def.kind == crate::model::TypeKind::Interface,
            );
        }
        if self.tables.instance.contains_key(candidate)
            || self.tables.supers.contains_key(candidate)
            || self.tables.interfaces.contains_key(candidate)
        {
            if let Some(found) = self.search_swc(candidate, decl, owner_pkg) {
                return CandidateOutcome::Found(found);
            }
            let next = self
                .tables
                .supers
                .get(candidate)
                .cloned()
                .into_iter()
                .collect();
            return CandidateOutcome::Next(next, self.tables.interfaces.contains_key(candidate));
        }
        if self.builtins.contains_key(candidate) {
            if let Some(found) = self.search_builtin(candidate, decl) {
                return CandidateOutcome::Found(found);
            }
            let next = self
                .builtins
                .get(candidate)
                .and_then(|t| t.supers.first())
                .cloned()
                .into_iter()
                .collect();
            return CandidateOutcome::Next(next, false);
        }
        if candidate == "Object" {
            CandidateOutcome::Resolved
        } else {
            CandidateOutcome::Open
        }
    }

    pub(crate) fn lookup(&self, decl: &MemberDecl, owner_def: &TypeDef) -> Lookup {
        // Level-wise chain walk: base candidates are
        // alternatives for one written name (first resolving
        // candidate wins for classes; interfaces walk every
        // branch). An unresolved written base opens the chain.
        let mut level: Vec<String> = Self::parsed_bases(owner_def);
        let mut visited: HashSet<String> = HashSet::new();
        let mut multi = decl.owner_is_interface;
        let mut saw_open = false;
        loop {
            if level.is_empty() {
                return if saw_open {
                    Lookup::Open
                } else {
                    Lookup::Complete
                };
            }
            let mut next: Vec<String> = Vec::new();
            let mut resolved_any = false;
            for candidate in level {
                if !visited.insert(candidate.clone()) {
                    resolved_any = true;
                    continue;
                }
                match self.step_candidate(&candidate, decl, &owner_def.package) {
                    CandidateOutcome::Found(found) => return Lookup::Found(found),
                    CandidateOutcome::Next(step_next, upgrade) => {
                        resolved_any = true;
                        multi |= upgrade;
                        next.extend(step_next);
                        if !multi {
                            break;
                        }
                    }
                    CandidateOutcome::Resolved => {
                        resolved_any = true;
                        if !multi {
                            break;
                        }
                    }
                    CandidateOutcome::Open => {
                        if multi {
                            saw_open = true;
                        }
                    }
                }
            }
            if !resolved_any {
                return Lookup::Open;
            }
            level = next;
        }
    }

    pub(crate) fn parsed_def(&self, dotted: &str) -> Option<&'a TypeDef> {
        self.parsed.get(dotted).copied()
    }

    pub(crate) fn interface_labels(&self, declaring_owner: &str, member_name: &str) -> Vec<String> {
        let mut ifaces: Vec<String> = Vec::new();
        if let Some(def) = self.parsed.get(declaring_owner) {
            for iface in &def.interfaces {
                for candidate in candidates_for(&def.package, &def.imports, iface) {
                    if self.parsed.contains_key(&candidate)
                        || self.tables.instance.contains_key(&candidate)
                    {
                        ifaces.push(candidate);
                        break;
                    }
                }
            }
        }
        if let Some(list) = self.tables.interfaces.get(declaring_owner) {
            for iface in list {
                if !ifaces.contains(iface) {
                    ifaces.push(iface.clone());
                }
            }
        }
        let mut labels = Vec::new();
        for iface in ifaces {
            let declares = self.parsed.get(&iface).is_some_and(|def| {
                def.members
                    .iter()
                    .any(|m| m.name == member_name && !m.is_static)
            }) || self
                .tables
                .instance
                .get(&iface)
                .is_some_and(|members| members.contains_key(member_name))
                || self
                    .builtins
                    .get(&iface)
                    .is_some_and(|t| t.instance.contains_key(member_name));
            if declares {
                labels.push(colon_form(&iface));
            }
        }
        labels
    }
}

/// Resolve every surface's recorded member declarations
/// against inherited base members.
pub(crate) fn resolve_inherited(
    surfaces: &mut [&mut Surface],
    documents: &[Document],
    tables: &LibraryMemberTables,
    builtins: &HashMap<String, BuiltinType>,
) {
    let index = Index::build(documents, tables, builtins);
    for surface in surfaces.iter_mut() {
        let decls = surface.member_decls.clone();
        for decl in &decls {
            check_decl(&index, surface, decl);
        }
        sort_conflict_refs(surface);
    }
}
