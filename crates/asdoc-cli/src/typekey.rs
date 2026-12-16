//! Type-key resolution across parsed types and builtin
//! tables (see `universe` and `builtins`).

use crate::builtins::{is_simple_builtin, vector_elem, vector_key, vector_token_elem};
use crate::resolve::candidates_for;
use crate::universe::{Universe, base_of};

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
            return Some(crate::builtins::VECTOR_OBJECT_KEY.to_string());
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
            return Some(crate::builtins::VECTOR_OBJECT_KEY.to_string());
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
