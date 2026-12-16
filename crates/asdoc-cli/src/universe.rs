//! Resolution universe for staged compile checks: parsed type
//! and package-level member names, per-type member tables,
//! ancestry closure, and member-check resolution (`this.…`,
//! typed receivers, type-name receivers), split out of `select`.

use std::collections::{HashMap, HashSet};

use crate::discover;
use crate::model::{Access, Document, TypeKind};
use crate::resolve::{candidates_for, colon_form};
use crate::surface::{MemberCheck, MemberRoot, SurfaceRef};

/// Member facts for one parsed type.
#[derive(Clone, Debug)]
pub(crate) struct MemberInfo {
    ty: Option<String>,
    is_static: bool,
    is_private: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct TypeInfo {
    members: HashMap<String, MemberInfo>,
    bases: Vec<String>,
    dynamic: bool,
    package: String,
    imports: Vec<String>,
}

/// Resolution universe for staged checks: parsed types, package
/// level members, member tables and ancestry closure.
pub(crate) struct Universe<'a, S: std::hash::BuildHasher> {
    types: HashSet<String>,
    pkg_members: HashSet<String>,
    swc: &'a HashSet<String, S>,
    source_roots: &'a [String],
    infos: HashMap<String, TypeInfo>,
    effective_cache: HashMap<String, Option<HashMap<String, MemberInfo>>>,
}

impl<'a, S: std::hash::BuildHasher> Universe<'a, S> {
    pub(crate) fn build(
        documents: &[&Document],
        swc: &'a HashSet<String, S>,
        source_roots: &'a [String],
    ) -> Self {
        let mut universe = Universe {
            types: HashSet::new(),
            pkg_members: HashSet::new(),
            swc,
            source_roots,
            infos: HashMap::new(),
            effective_cache: HashMap::new(),
        };
        for doc in documents {
            for pkg in &doc.packages {
                for member in &pkg.members {
                    universe
                        .pkg_members
                        .insert(format!("{}.{}", pkg.name, member.name));
                }
                for ty in &pkg.types {
                    universe.types.insert(ty.dotted());
                    let mut members: HashMap<String, MemberInfo> = HashMap::new();
                    for member in &ty.members {
                        let info = MemberInfo {
                            ty: member.ty.clone(),
                            is_static: member.is_static,
                            is_private: member.access == Access::Private,
                        };
                        match members.get_mut(&member.name) {
                            Some(existing) if existing.ty.is_some() => {}
                            slot => {
                                let _ = slot;
                                members.insert(member.name.clone(), info);
                            }
                        }
                    }
                    let bases = match ty.kind {
                        TypeKind::Class => ty.base.iter().cloned().collect(),
                        TypeKind::Interface => ty.bases.clone(),
                    };
                    universe.infos.insert(
                        ty.dotted(),
                        TypeInfo {
                            members,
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
            // Inherited members bind unqualified value references
            // when the owner's ancestry is closed (parsed); when
            // it is open (SWC/unknown base) the reference cannot
            // be distinguished from an inherited member, so it is
            // suppressed (probed: inherited SWC calls pass,
            // undefined names in such classes are not reported).
            match self.effective_members(owner) {
                None => return true,
                Some(members) => {
                    if members.contains_key(ident) {
                        return true;
                    }
                }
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

    /// Effective (own + inherited) members of a type, or `None`
    /// when ancestry is open (SWC or otherwise unparsed base).
    fn effective_members(&mut self, dotted: &str) -> Option<HashMap<String, MemberInfo>> {
        let mut visiting = HashSet::new();
        self.effective_inner(dotted, &mut visiting)
    }

    fn effective_inner(
        &mut self,
        dotted: &str,
        visiting: &mut HashSet<String>,
    ) -> Option<HashMap<String, MemberInfo>> {
        if let Some(cached) = self.effective_cache.get(dotted) {
            return cached.clone();
        }
        let info = self.infos.get(dotted)?.clone();
        if !visiting.insert(dotted.to_string()) {
            return None;
        }
        let mut effective = info.members.clone();
        let mut open = false;
        for base in &info.bases {
            if is_builtin_token(base) {
                continue;
            }
            let candidates = candidates_for(&info.package, &info.imports, base);
            let winner = candidates
                .iter()
                .find(|candidate| self.infos.contains_key(*candidate))
                .cloned();
            let Some(winner) = winner else {
                open = true;
                break;
            };
            let Some(base_members) = self.effective_inner(&winner, visiting) else {
                open = true;
                break;
            };
            for (name, member) in base_members {
                if !member.is_private {
                    effective.entry(name).or_insert(member);
                }
            }
        }
        visiting.remove(dotted);
        let result = if open { None } else { Some(effective) };
        self.effective_cache
            .insert(dotted.to_string(), result.clone());
        result
    }

    pub(crate) fn resolve_member_check(
        &mut self,
        check: &MemberCheck,
        fallback: &[(usize, String)],
    ) -> Vec<(usize, String)> {
        match &check.root {
            MemberRoot::This(owner) => {
                let Some(effective) = self.effective_members(owner) else {
                    return Vec::new();
                };
                let display = if check.display_class {
                    "Class".to_string()
                } else {
                    colon_form(owner)
                };
                self.walk_chain(owner, effective, &check.chain, check, true, display)
            }
            MemberRoot::Typed(candidates) => {
                let Some(winner) = candidates
                    .iter()
                    .find(|candidate| self.infos.contains_key(*candidate))
                    .cloned()
                else {
                    return Vec::new();
                };
                if self.infos[&winner].dynamic {
                    return Vec::new();
                }
                let Some(effective) = self.effective_members(&winner) else {
                    return Vec::new();
                };
                self.walk_chain(
                    &winner,
                    effective,
                    &check.chain,
                    check,
                    true,
                    colon_form(&winner),
                )
            }
            MemberRoot::TypeName(name, simple_candidates) => {
                if let Some(winner) = simple_candidates
                    .iter()
                    .find(|candidate| self.infos.contains_key(*candidate))
                    .cloned()
                {
                    if self.infos[&winner].dynamic {
                        return Vec::new();
                    }
                    let Some(effective) = self.effective_members(&winner) else {
                        return Vec::new();
                    };
                    return self.walk_chain(
                        &winner,
                        effective,
                        &check.chain,
                        check,
                        false,
                        "Class".to_string(),
                    );
                }
                // Dotted type-name prefixes (`p.Known.K`).
                let mut segments: Vec<&str> = vec![name.as_str()];
                for (member, _) in &check.chain {
                    segments.push(member.as_str());
                }
                let mut swc_hit = simple_candidates
                    .iter()
                    .any(|candidate| self.swc.contains(candidate));
                for k in 2..=segments.len() {
                    let joined = segments[..k].join(".");
                    if self.infos.contains_key(&joined) {
                        if self.infos[&joined].dynamic {
                            return Vec::new();
                        }
                        let Some(effective) = self.effective_members(&joined) else {
                            return Vec::new();
                        };
                        return self.walk_chain(
                            &joined,
                            effective,
                            &check.chain[k - 1..],
                            check,
                            false,
                            "Class".to_string(),
                        );
                    }
                    if self.swc.contains(&joined) {
                        swc_hit = true;
                    }
                }
                if swc_hit
                    || simple_candidates
                        .iter()
                        .any(|candidate| self.pkg_members.contains(candidate))
                {
                    return Vec::new();
                }
                fallback.to_vec()
            }
        }
    }

    /// Walk a member chain through member tables; `instance_mode`
    /// is false only for the first selector of a type-name receiver
    /// (static members only, static type `Class`).
    #[allow(
        clippy::too_many_arguments,
        reason = "chain state (current type/display/mode) threaded explicitly"
    )]
    fn walk_chain(
        &mut self,
        start: &str,
        mut effective: HashMap<String, MemberInfo>,
        chain: &[(String, usize)],
        check: &MemberCheck,
        instance_mode: bool,
        first_display: String,
    ) -> Vec<(usize, String)> {
        let mut current = start.to_string();
        let mut display = first_display;
        for (index, (name, offset)) in chain.iter().enumerate() {
            let is_call = check.call_last && index + 1 == chain.len();
            let found = effective
                .get(name)
                .filter(|member| index != 0 || instance_mode || member.is_static);
            let Some(member) = found.cloned() else {
                let body = if is_call {
                    format!(
                        "Call to a possibly undefined method {name} through a reference with static type {display}."
                    )
                } else {
                    format!(
                        "Access of possibly undefined property {name} through a reference with static type {display}."
                    )
                };
                return vec![(*offset, body)];
            };
            if index + 1 == chain.len() {
                return Vec::new();
            }
            let Some(ty_token) = member.ty.clone() else {
                return Vec::new();
            };
            let (package, imports) = {
                let info = &self.infos[&current];
                (info.package.clone(), info.imports.clone())
            };
            let candidates = candidates_for(&package, &imports, &ty_token);
            let Some(winner) = candidates
                .iter()
                .find(|candidate| self.infos.contains_key(*candidate))
                .cloned()
            else {
                return Vec::new();
            };
            let Some(next) = self.effective_members(&winner) else {
                return Vec::new();
            };
            display = colon_form(&winner);
            current = winner;
            effective = next;
        }
        Vec::new()
    }
}

fn is_builtin_token(token: &str) -> bool {
    !token.contains('.') && !token.contains(':') && crate::surface::BUILTINS.contains(&token)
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
    if universe.is_resolved(reference) {
        return Vec::new();
    }
    reference.diagnostics.clone()
}
