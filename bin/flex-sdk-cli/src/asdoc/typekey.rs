//! Type-key resolution across parsed types and builtin
//! tables (see `universe` and `builtins`).

use crate::asdoc::builtins::{is_simple_builtin, vector_elem, vector_key, vector_token_elem};
use crate::asdoc::resolve::candidates_for;
use crate::asdoc::universe::{Universe, base_of};

impl<S: std::hash::BuildHasher> Universe<'_, S> {
    /// Resolve a type token to a type key (parsed dotted name,
    /// builtin name, or synthesized `Vector.<elem>`).
    pub(crate) fn key_from_token(
        &self,
        token: &str,
        package: &str,
        imports: &[String],
    ) -> Option<String> {
        let token = token.trim();
        if token.is_empty() || token == "*" {
            return None;
        }
        if let Some(elem) = vector_token_elem(token) {
            let elem_key = self
                .key_from_token(&elem, package, imports)
                .unwrap_or_else(|| elem.replace("::", ".").replace(':', "."));
            return Some(vector_key(&elem_key));
        }
        for candidate in candidates_for(package, imports, token) {
            if self.infos.contains_key(&candidate) {
                return Some(candidate);
            }
        }
        if token == "void" {
            return Some("void".to_string());
        }
        if token == "Vector" {
            return Some(crate::asdoc::builtins::VECTOR_OBJECT_KEY.to_string());
        }
        if !token.contains('.') && !token.contains(':') && is_simple_builtin(token) {
            return Some(token.to_string());
        }
        candidates_for(package, imports, token)
            .into_iter()
            .find(|candidate| self.builtins.contains_key(candidate))
    }

    /// First candidate resolving to a known type key; parsed
    /// winners take precedence over builtin leaf fallbacks.
    pub(crate) fn key_from_candidates(&self, candidates: &[String]) -> Option<String> {
        for candidate in candidates {
            if self.infos.contains_key(candidate) {
                return Some(candidate.clone());
            }
        }
        for candidate in candidates {
            if let Some(key) = self.key_from_candidate(candidate) {
                return Some(key);
            }
        }
        None
    }

    fn key_from_candidate(&self, candidate: &str) -> Option<String> {
        if self.builtins.contains_key(candidate) {
            return Some(candidate.to_string());
        }
        if let Some(elem) = vector_token_elem(candidate) {
            let elem_key = self
                .key_from_candidates(&candidates_for("", &[], &elem))
                .unwrap_or_else(|| elem.replace("::", ".").replace(':', "."));
            return Some(vector_key(&elem_key));
        }
        let leaf = base_of(candidate);
        if leaf == "Vector" {
            return Some(crate::asdoc::builtins::VECTOR_OBJECT_KEY.to_string());
        }
        if leaf == "void" && !candidate.contains('.') {
            return Some("void".to_string());
        }
        if is_simple_builtin(leaf) {
            return Some(leaf.to_string());
        }
        None
    }

    /// Whether access on this type key is checked (sealed and
    /// closed), with the `Function`/`Vector.<T>` special cases.
    pub(crate) fn key_checked(&self, key: &str, open: bool) -> bool {
        if key == "Function" || vector_elem(key).is_some() {
            return true;
        }
        if let Some(info) = self.infos.get(key) {
            return !info.dynamic && !open;
        }
        self.builtins.get(key).is_some_and(|info| !info.dynamic)
    }
}

use std::collections::{HashMap, HashSet};

use crate::asdoc::universe::{BareBind, BareOutcome, MemberInfo, MemberKind};

fn bind_of(member: &MemberInfo) -> Option<BareBind> {
    match member.kind {
        MemberKind::Method => Some(BareBind::Call(member.ty.clone())),
        MemberKind::Setter => None,
        MemberKind::Getter | MemberKind::Field => Some(BareBind::Value(member.ty.clone())),
    }
}

impl<S: std::hash::BuildHasher> Universe<'_, S> {
    /// Resolve a bare identifier against an owner's ancestry:
    /// parsed sources, builtin tables and loaded SWC ABC
    /// tables (bare-reference stage only — typed receivers
    /// keep their own resolution in `memberwalk`). Probed
    /// against the reference: inherited SWC members bind,
    /// undefined names in classes with loaded SWC ancestry
    /// report, and names under an unknown base stay
    /// suppressed (ASC slot lookup over the subclass
    /// prototype, `ConstantEvaluator.java:543-566,803-818`;
    /// the source subclass frame is non-dynamic even when
    /// the SWC base is dynamic, `FlowAnalyzer.java:4424`).
    pub(crate) fn bare_outcome(&mut self, owner: &str, ident: &str) -> BareOutcome {
        let (map, closed) = self.bare_map(owner);
        if let Some(bind) = map.get(ident) {
            return BareOutcome::Bound(bind.clone());
        }
        if closed {
            BareOutcome::MissingClosed
        } else {
            BareOutcome::MissingOpen
        }
    }

    fn bare_map(&mut self, key: &str) -> (HashMap<String, BareBind>, bool) {
        let mut visiting = HashSet::new();
        self.bare_inner(key, &mut visiting)
    }

    fn bare_inner(
        &mut self,
        key: &str,
        visiting: &mut HashSet<String>,
    ) -> (HashMap<String, BareBind>, bool) {
        if let Some(cached) = self.bare_cache.get(key) {
            return cached.clone();
        }
        if self.builtins.contains_key(key) || vector_elem(key).is_some() {
            let mut map: HashMap<String, BareBind> = self
                .builtin_effective(key)
                .iter()
                .filter_map(|(name, m)| bind_of(m).map(|b| (name.clone(), b)))
                .collect();
            let mut seen = HashSet::new();
            self.add_builtin_statics(key, &mut map, &mut seen);
            let result = (map, true);
            self.bare_cache.insert(key.to_string(), result.clone());
            return result;
        }
        let (own, bases, package, imports) = if let Some(info) = self.infos.get(key) {
            let mut own: HashMap<String, BareBind> = HashMap::new();
            for (name, member) in info.instance.iter().chain(&info.statics) {
                if let Some(bind) = bind_of(member) {
                    own.entry(name.clone()).or_insert(bind);
                }
            }
            (
                own,
                info.bases.clone(),
                info.package.clone(),
                info.imports.clone(),
            )
        } else if self.library_present(key) {
            let mut own: HashMap<String, BareBind> = HashMap::new();
            for (is_static, source) in [
                (false, &self.library_tables.instance),
                (true, &self.library_tables.statics),
            ] {
                for (name, member) in crate::asdoc::builtins::public_members(source, key, is_static)
                {
                    if let Some(bind) = bind_of(&member) {
                        own.entry(name).or_insert(bind);
                    }
                }
            }
            let bases = self
                .library_tables
                .supers
                .get(key)
                .cloned()
                .into_iter()
                .collect();
            (own, bases, String::new(), Vec::new())
        } else {
            return (HashMap::new(), false);
        };
        if !visiting.insert(key.to_string()) {
            return (own, false);
        }
        let mut map = own;
        let mut closed = true;
        for base in &bases {
            let Some(base_key) = self.key_from_token(base, &package, &imports).or_else(|| {
                candidates_for(&package, &imports, base)
                    .into_iter()
                    .find(|candidate| self.library_present(candidate))
            }) else {
                closed = false;
                break;
            };
            let (base_map, base_closed) = self.bare_inner(&base_key, visiting);
            for (name, bind) in base_map {
                map.entry(name).or_insert(bind);
            }
            if !base_closed {
                closed = false;
                break;
            }
        }
        visiting.remove(key);
        let result = (map, closed);
        self.bare_cache.insert(key.to_string(), result.clone());
        result
    }

    fn library_present(&self, key: &str) -> bool {
        self.library_tables.instance.contains_key(key)
            || self.library_tables.statics.contains_key(key)
            || self.library_tables.supers.contains_key(key)
            || self.library_tables.dynamic.contains(key)
    }

    fn add_builtin_statics(
        &self,
        key: &str,
        map: &mut HashMap<String, BareBind>,
        seen: &mut HashSet<String>,
    ) {
        for (name, member) in self.own_statics(key) {
            if let Some(bind) = bind_of(&member) {
                map.entry(name).or_insert(bind);
            }
        }
        if let Some(info) = self.builtins.get(key) {
            for sup in &info.supers {
                if seen.insert(sup.clone()) {
                    self.add_builtin_statics(sup, map, seen);
                }
            }
        }
    }
}

use crate::asdoc::surface::SurfaceRef;

impl<S: std::hash::BuildHasher> Universe<'_, S> {
    /// Parameter-default bare references (probed): a bound
    /// callable is clean only with an explicit `void` return;
    /// every other binding reports just the
    /// parameter-initializer diagnostic; an open ancestry
    /// suppresses the undefined-name error but not the
    /// initializer diagnostic. `None` falls through to normal
    /// resolution (closed-and-missing, or no binding found).
    pub(crate) fn resolve_param_default(
        &mut self,
        reference: &SurfaceRef,
    ) -> Option<Vec<(usize, String)>> {
        if let (Some(ident), Some(owner)) = (&reference.ident, &reference.ancestry_for) {
            match self.bare_outcome(owner, ident) {
                BareOutcome::Bound(BareBind::Value(ty))
                    if reference.is_call
                        && ty
                            .as_deref()
                            .is_some_and(|t| !crate::asdoc::surface::is_callable_type_token(t)) =>
                {
                    return Some(reference.diagnostics.clone());
                }
                BareOutcome::Bound(BareBind::Call(Some(ret))) if base_of(&ret) == "void" => {
                    return Some(Vec::new());
                }
                BareOutcome::Bound(_) | BareOutcome::MissingOpen => {
                    return Some(param_init_only(reference));
                }
                BareOutcome::MissingClosed => {}
            }
        }
        let ret = reference
            .candidates
            .iter()
            .find_map(|candidate| self.pkg_func_returns.get(candidate))?;
        if base_of(ret) == "void" {
            Some(Vec::new())
        } else {
            Some(param_init_only(reference))
        }
    }
}

/// The parameter-initializer diagnostic paired with a bare
/// reference, if present.
fn param_init_only(reference: &SurfaceRef) -> Vec<(usize, String)> {
    if let Some(diag) = reference
        .diagnostics
        .iter()
        .find(|(_, msg)| msg == crate::asdoc::news::PARAM_INIT_MSG)
    {
        return vec![diag.clone()];
    }
    reference
        .diagnostics
        .first()
        .map_or_else(Vec::new, |(offset, _)| {
            vec![(*offset, crate::asdoc::news::PARAM_INIT_MSG.to_string())]
        })
}
