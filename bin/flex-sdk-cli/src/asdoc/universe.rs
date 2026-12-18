//! Resolution universe for staged compile checks: parsed type
//! and package-level member names, per-type member tables,
//! ancestry closure, and type-key resolution across parsed
//! types and ASC-context builtin tables (see `builtins`).
//! Member-chain walking lives in `memberwalk`.

use std::collections::{HashMap, HashSet};

use flex_swc::LibraryMemberTables;

use crate::asdoc::builtins::{BuiltinType, vector_elem};
use crate::asdoc::discover;
use crate::asdoc::model::{Access, Document, MemberKind as ModelMemberKind, TypeKind};
use crate::asdoc::resolve::colon_form;
use crate::asdoc::surface::SurfaceRef;

/// Member facts for one parsed or builtin type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MemberKind {
    Method,
    Getter,
    Setter,
    Field,
}

#[derive(Clone, Debug)]
pub(crate) struct MemberInfo {
    pub ty: Option<String>,
    pub kind: MemberKind,
    pub is_static: bool,
    pub is_private: bool,
}

impl MemberInfo {
    /// Callable as a method: a method trait, or a
    /// function/class/`*`/`Object`-typed member (probed:
    /// calling a getter/field/const is the inaccessible-method
    /// error, `ConstantEvaluator.java:530-540`).
    pub(crate) fn callable(&self) -> bool {
        if self.kind == MemberKind::Method {
            return true;
        }
        match self.ty.as_deref() {
            Some(token) => matches!(base_of(token), "Function" | "Class" | "*" | "Object"),
            None => false,
        }
    }
}

/// Leaf base name of a type token (`a.b.C<T>` → `C`).
pub(crate) fn base_of(token: &str) -> &str {
    let token = token.split('<').next().unwrap_or(token);
    token.rsplit(['.', ':']).next().unwrap_or(token)
}

#[derive(Clone, Debug)]
pub(crate) struct TypeInfo {
    pub instance: HashMap<String, MemberInfo>,
    pub statics: HashMap<String, MemberInfo>,
    pub bases: Vec<String>,
    pub dynamic: bool,
    pub package: String,
    pub imports: Vec<String>,
}

/// How a bare identifier binds in an owner's ancestry
/// (bare-reference stage only; typed receivers are
/// unaffected, see `typekey::bare_outcome`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum BareBind {
    /// Method slot; payload is the declared return type token.
    Call(Option<String>),
    /// Value slot (field/getter); payload is the declared type.
    Value(Option<String>),
}

/// Outcome of resolving a bare identifier against an owner's
/// ancestry (parsed sources, builtin tables, loaded SWC ABC
/// tables).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum BareOutcome {
    Bound(BareBind),
    /// Ancestry fully known and the name is absent: report.
    MissingClosed,
    /// Ancestry reaches an unknown base: suppress (body) —
    /// the name cannot be distinguished from an inherited
    /// SWC member.
    MissingOpen,
}

/// Resolution universe for staged checks: parsed types, package
/// level members, member tables and ancestry closure.
pub(crate) struct Universe<'a, S: std::hash::BuildHasher> {
    pub types: HashSet<String>,
    pub pkg_members: HashSet<String>,
    /// Dotted package function → declared return type token.
    pub pkg_func_returns: HashMap<String, String>,
    pub swc: &'a HashSet<String, S>,
    pub source_roots: &'a [String],
    pub infos: HashMap<String, TypeInfo>,
    /// ASC-context builtin tables by type key.
    pub builtins: HashMap<String, BuiltinType>,
    /// Split ABC tables from loaded SWCs (all classes; used
    /// for bare-reference ancestry only).
    pub library_tables: &'a LibraryMemberTables,
    pub bare_cache: HashMap<String, (HashMap<String, BareBind>, bool)>,
    effective_cache: HashMap<String, (HashMap<String, MemberInfo>, bool)>,
    builtin_cache: HashMap<String, HashMap<String, MemberInfo>>,
}

impl<'a, S: std::hash::BuildHasher> Universe<'a, S> {
    pub(crate) fn build(
        documents: &[&Document],
        swc: &'a HashSet<String, S>,
        source_roots: &'a [String],
        runtime_tables: &'a LibraryMemberTables,
    ) -> Self {
        let mut universe = Universe {
            types: HashSet::new(),
            pkg_members: HashSet::new(),
            pkg_func_returns: HashMap::new(),
            swc,
            source_roots,
            infos: HashMap::new(),
            builtins: crate::asdoc::builtins::merged_tables(runtime_tables),
            library_tables: runtime_tables,
            bare_cache: HashMap::new(),
            effective_cache: HashMap::new(),
            builtin_cache: HashMap::new(),
        };
        for doc in documents {
            for pkg in &doc.packages {
                for member in &pkg.members {
                    let dotted = if pkg.name.is_empty() {
                        member.name.clone()
                    } else {
                        format!("{}.{}", pkg.name, member.name)
                    };
                    universe.pkg_members.insert(dotted.clone());
                    if member.kind == ModelMemberKind::Method
                        && let Some(ty) = &member.ty
                    {
                        universe.pkg_func_returns.insert(dotted, ty.clone());
                    }
                }
                for ty in &pkg.types {
                    universe.types.insert(ty.dotted());
                    let mut instance: HashMap<String, MemberInfo> = HashMap::new();
                    let mut statics: HashMap<String, MemberInfo> = HashMap::new();
                    for member in &ty.members {
                        let info = MemberInfo {
                            ty: member.ty.clone(),
                            kind: match member.kind {
                                ModelMemberKind::Method | ModelMemberKind::Constructor => {
                                    MemberKind::Method
                                }
                                ModelMemberKind::Getter => MemberKind::Getter,
                                ModelMemberKind::Setter => MemberKind::Setter,
                                ModelMemberKind::Field => MemberKind::Field,
                            },
                            is_static: member.is_static,
                            is_private: member.access == Access::Private,
                        };
                        let table = if member.is_static {
                            &mut statics
                        } else {
                            &mut instance
                        };
                        insert_member(table, &member.name, info);
                    }
                    let bases = match ty.kind {
                        TypeKind::Class => ty.base.iter().cloned().collect(),
                        TypeKind::Interface => ty.bases.clone(),
                    };
                    universe.infos.insert(
                        ty.dotted(),
                        TypeInfo {
                            instance,
                            statics,
                            bases,
                            dynamic: ty.is_dynamic,
                            package: ty.package.clone(),
                            imports: ty.imports.clone(),
                        },
                    );
                }
            }
        }
        universe
    }

    pub(crate) fn is_resolved(&mut self, reference: &SurfaceRef) -> bool {
        if let (Some(ident), Some(owner)) = (&reference.ident, &reference.ancestry_for) {
            // Bare references bind through the owner's full
            // ancestry (parsed sources, builtin tables, loaded
            // SWC ABC tables — see `typekey::bare_outcome`).
            // Only a fully-known ancestry with no binding
            // falls through to reporting.
            match self.bare_outcome(owner, ident) {
                BareOutcome::Bound(_) | BareOutcome::MissingOpen => return true,
                BareOutcome::MissingClosed => {}
            }
        }
        reference.candidates.iter().any(|candidate| {
            self.types.contains(candidate)
                || self.pkg_members.contains(candidate)
                || self.swc.contains(candidate)
                || (reference.allow_file
                    && discover::find_type_file(candidate, self.source_roots).is_some())
        })
    }

    /// Effective (own + inherited) instance members of a parsed
    /// type plus whether its ancestry is open (SWC or otherwise
    /// unparsed base; known members are still returned).
    pub(crate) fn effective_members(
        &mut self,
        dotted: &str,
    ) -> (HashMap<String, MemberInfo>, bool) {
        let mut visiting = HashSet::new();
        self.effective_inner(dotted, &mut visiting)
    }

    fn effective_inner(
        &mut self,
        dotted: &str,
        visiting: &mut HashSet<String>,
    ) -> (HashMap<String, MemberInfo>, bool) {
        if let Some(cached) = self.effective_cache.get(dotted) {
            return cached.clone();
        }
        let Some(info) = self.infos.get(dotted).cloned() else {
            return (HashMap::new(), true);
        };
        if !visiting.insert(dotted.to_string()) {
            return (info.instance.clone(), true);
        }
        let mut effective = info.instance.clone();
        let mut open = false;
        for base in &info.bases {
            let Some(key) = self.key_from_token(base, &info.package, &info.imports) else {
                open = true;
                break;
            };
            let (base_members, base_open) = if self.infos.contains_key(&key) {
                self.effective_inner(&key, visiting)
            } else {
                (self.builtin_effective(&key), false)
            };
            for (name, member) in base_members {
                if !member.is_private {
                    effective.entry(name).or_insert(member);
                }
            }
            if base_open {
                open = true;
                break;
            }
        }
        visiting.remove(dotted);
        let result = (effective, open);
        self.effective_cache
            .insert(dotted.to_string(), result.clone());
        result
    }

    /// Effective instance members of a builtin type key
    /// (own + ancestry; `Vector.<T>` uses the template).
    pub(crate) fn builtin_effective(&mut self, key: &str) -> HashMap<String, MemberInfo> {
        let mut visiting = HashSet::new();
        self.builtin_effective_inner(key, &mut visiting)
    }

    fn builtin_effective_inner(
        &mut self,
        key: &str,
        visiting: &mut HashSet<String>,
    ) -> HashMap<String, MemberInfo> {
        let base_key = if vector_elem(key).is_some() {
            crate::asdoc::builtins::VECTOR_OBJECT_KEY.to_string()
        } else {
            key.to_string()
        };
        if let Some(cached) = self.builtin_cache.get(&base_key) {
            return cached.clone();
        }
        let Some(info) = self.builtins.get(&base_key).cloned() else {
            return HashMap::new();
        };
        if !visiting.insert(base_key.clone()) {
            return info.instance.clone();
        }
        let mut effective = info.instance.clone();
        for sup in &info.supers {
            let base_members = self.builtin_effective_inner(sup, visiting);
            for (name, member) in base_members {
                effective.entry(name).or_insert(member);
            }
        }
        visiting.remove(&base_key);
        self.builtin_cache.insert(base_key, effective.clone());
        effective
    }

    /// `(effective instance members, ancestry open)` for a type key.
    pub(crate) fn instance_table(&mut self, key: &str) -> (HashMap<String, MemberInfo>, bool) {
        if self.infos.contains_key(key) {
            self.effective_members(key)
        } else if vector_elem(key).is_some() || self.builtins.contains_key(key) {
            (self.builtin_effective(key), false)
        } else {
            (HashMap::new(), true)
        }
    }

    /// Own static members of a type key (statics are not
    /// inherited — probed for parsed and builtin subclasses).
    pub(crate) fn own_statics(&self, key: &str) -> HashMap<String, MemberInfo> {
        if let Some(info) = self.infos.get(key) {
            return info.statics.clone();
        }
        let base_key = if vector_elem(key).is_some() {
            crate::asdoc::builtins::VECTOR_OBJECT_KEY
        } else {
            key
        };
        self.builtins
            .get(base_key)
            .map_or_else(HashMap::new, |info| info.statics.clone())
    }

    /// `(package, imports)` context for resolving member return
    /// tokens declared on a type key.
    pub(crate) fn context_of(&self, key: &str) -> (String, Vec<String>) {
        self.infos.get(key).map_or_else(
            || (String::new(), Vec::new()),
            |info| (info.package.clone(), info.imports.clone()),
        )
    }
}

/// Display form of a type key in diagnostics.
pub(crate) fn key_display(key: &str) -> String {
    if let Some(elem) = vector_elem(key) {
        return format!("__AS3__.vec:Vector.<{}>", key_display(elem));
    }
    colon_form(key)
}

fn insert_member(table: &mut HashMap<String, MemberInfo>, name: &str, info: MemberInfo) {
    match table.get_mut(name) {
        Some(existing) if existing.ty.is_some() => {}
        slot => {
            let _ = slot;
            table.insert(name.to_string(), info);
        }
    }
}

/// Diagnostics for one reference after resolution (empty when the
/// reference resolves or is suppressed).
pub(crate) fn resolve_reference<S: std::hash::BuildHasher>(
    reference: &SurfaceRef,
    universe: &mut Universe<'_, S>,
) -> Vec<(usize, String)> {
    if let Some(check) = &reference.member_check {
        return universe.resolve_member_check(check, &reference.diagnostics);
    }
    if reference.unconditional {
        return reference.diagnostics.clone();
    }
    if reference.param_default
        && let Some(diagnostics) = universe.resolve_param_default(reference)
    {
        return diagnostics;
    }
    // Calling a bound non-callable inherited value (getter or
    // field) reports the plain undefined-method error.
    if reference.is_call
        && let (Some(ident), Some(owner)) = (&reference.ident, &reference.ancestry_for)
        && let BareOutcome::Bound(BareBind::Value(ty)) = universe.bare_outcome(owner, ident)
        && ty
            .as_deref()
            .is_some_and(|t| !crate::asdoc::surface::is_callable_type_token(t))
    {
        return reference
            .diagnostics
            .first()
            .map_or_else(Vec::new, |diag| vec![diag.clone()]);
    }
    if universe.is_resolved(reference) {
        return Vec::new();
    }
    reference.diagnostics.clone()
}
