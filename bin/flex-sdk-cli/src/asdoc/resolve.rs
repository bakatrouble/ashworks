//! Type-reference resolution over the documented set and reference
//! extraction for dependency discovery.
//!
//! The reference resolves type names through ASC's compilation
//! context (`ReferenceValue` slots include player globals and SWC
//! types). This port resolves names against the types actually
//! documented, using source-qualified names, same-package lookup and
//! the file's import directives (`explicit import` then `.*`).
//! Unresolved names keep the source spelling (documented gap: no
//! player-global / SWC-ABC resolution).

use std::collections::{HashMap, HashSet};

use crate::asdoc::model::{Document, MemberKind, TypeDef};

/// Map from colon fullname (`pkg:Name`) and dotted name (`pkg.Name`)
/// to `(package index, type index)`.
pub type TypeMap = HashMap<String, (usize, usize)>;

#[must_use]
pub fn type_map(doc: &Document) -> TypeMap {
    let mut map = HashMap::new();
    for (pi, pkg) in doc.packages.iter().enumerate() {
        for (ti, ty) in pkg.types.iter().enumerate() {
            map.insert(ty.fullname(), (pi, ti));
            map.insert(ty.dotted(), (pi, ti));
        }
    }
    map
}

/// Resolve `raw` to a documented type's colon fullname, trying in
/// order: an explicitly qualified name, same-package lookup, exact
/// imports, wildcard imports.
#[must_use]
pub fn resolve_ref(map: &TypeMap, owner: &TypeDef, raw: &str) -> Option<(usize, usize)> {
    let name = raw.trim();
    if name.is_empty() || name == "*" {
        return None;
    }
    if let Some(hit) = map.get(name) {
        return Some(*hit);
    }
    if name.contains('.') || name.contains(':') {
        return None;
    }
    let same = if owner.package.is_empty() {
        name.to_string()
    } else {
        format!("{}:{}", owner.package, name)
    };
    if let Some(hit) = map.get(&same) {
        return Some(*hit);
    }
    let dotted_same = if owner.package.is_empty() {
        name.to_string()
    } else {
        format!("{}.{}", owner.package, name)
    };
    if let Some(hit) = map.get(&dotted_same) {
        return Some(*hit);
    }
    for import in &owner.imports {
        if import.ends_with(".*") {
            continue;
        }
        let leaf = import.rsplit('.').next().unwrap_or("");
        if leaf == name
            && let Some(hit) = map.get(import.as_str())
        {
            return Some(*hit);
        }
    }
    for import in &owner.imports {
        if let Some(prefix) = import.strip_suffix(".*") {
            let dotted = format!("{prefix}.{name}");
            if let Some(hit) = map.get(&dotted) {
                return Some(*hit);
            }
        }
    }
    None
}

/// Resolved fullname for display (`pkg:Name`), or the raw source
/// spelling when the reference is outside the documented set.
#[must_use]
pub fn display_ref(doc: &Document, map: &TypeMap, owner: &TypeDef, raw: &str) -> String {
    if let Some((pi, ti)) = resolve_ref(map, owner, raw)
        && let Some(ty) = doc.packages.get(pi).and_then(|p| p.types.get(ti))
    {
        return ty.fullname();
    }
    colon_form(raw)
}

/// Resolution context for emitters: documented types plus the class
/// names known from loaded SWC catalogs (whose ABC supplies types in
/// the reference; catalogs carry no doc comments).
pub struct RefContext<'a> {
    pub doc: &'a Document,
    pub map: TypeMap,
    pub swc_classes: &'a HashSet<String>,
}

impl<'a> RefContext<'a> {
    #[must_use]
    pub fn new(doc: &'a Document, swc_classes: &'a HashSet<String>) -> Self {
        Self {
            doc,
            map: type_map(doc),
            swc_classes,
        }
    }

    /// Render a type reference the way the reference `getRefName`
    /// does for `toplevel.xml`: documented types resolve to their
    /// colon fullname, SWC catalog classes resolve through the
    /// owner's package/imports, everything else keeps the
    /// source-qualified spelling.
    #[must_use]
    pub fn display(&self, owner: &TypeDef, raw: &str) -> String {
        if let Some((pi, ti)) = resolve_ref(&self.map, owner, raw)
            && let Some(ty) = self.doc.packages.get(pi).and_then(|p| p.types.get(ti))
        {
            return ty.fullname();
        }
        let cleaned = raw.trim().replace(':', ".");
        for candidate in swc_candidates(owner, &cleaned) {
            if self.swc_classes.contains(&candidate) {
                return colon_form(&candidate);
            }
        }
        colon_form(raw)
    }
}

/// Candidate dotted names for a reference token under `package`
/// with the file's `imports` in scope: qualified tokens stand
/// alone, unqualified tokens try the same package, exact imports
/// and wildcard imports. Shared by dependency discovery, SWC
/// lookup and missing-reference diagnostics (`surface`).
#[must_use]
pub fn candidates_for(package: &str, imports: &[String], raw: &str) -> Vec<String> {
    let cleaned = raw.replace("::", ".").replace(':', ".");
    let cleaned = cleaned.trim_matches('.');
    if cleaned.is_empty() {
        return Vec::new();
    }
    if cleaned.contains('.') {
        return vec![cleaned.to_string()];
    }
    let mut out = Vec::new();
    if package.is_empty() {
        out.push(cleaned.to_string());
    } else {
        out.push(format!("{package}.{cleaned}"));
    }
    for import in imports {
        if let Some(prefix) = import.strip_suffix(".*") {
            out.push(format!("{prefix}.{cleaned}"));
        } else if import.rsplit('.').next() == Some(cleaned) {
            out.push(import.clone());
        }
    }
    out
}

fn swc_candidates(owner: &TypeDef, cleaned: &str) -> Vec<String> {
    let mut out = Vec::new();
    if cleaned.is_empty() {
        return out;
    }
    if cleaned.contains('.') {
        out.push(cleaned.to_string());
        return out;
    }
    if owner.package.is_empty() {
        out.push(cleaned.to_string());
    } else {
        out.push(format!("{}.{}", owner.package, cleaned));
    }
    for import in &owner.imports {
        if let Some(prefix) = import.strip_suffix(".*") {
            out.push(format!("{prefix}.{cleaned}"));
        } else if import.rsplit('.').next() == Some(cleaned) {
            out.push(import.clone());
        }
    }
    out
}

/// Source type name → reference fullname form (`a.b.C` → `a.b:C`);
/// generics and wildcards keep the source spelling (the reference
/// mangles `Vector.<int>` to `Vector$int` — deferred).
#[must_use]
pub fn colon_form(raw: &str) -> String {
    let ty = raw.trim();
    if ty.contains('<') || ty.contains('*') || ty.contains('?') || ty.contains(':') {
        return ty.to_string();
    }
    match ty.rfind('.') {
        Some(at) => format!("{}:{}", &ty[..at], &ty[at + 1..]),
        None => ty.to_string(),
    }
}

/// Collect identifier chains (`a.b.C`) out of a type expression,
/// dropping generic brackets, array `*` and whitespace. Used for
/// dependency discovery and inheritDoc ancestor lookup.
#[must_use]
pub fn type_tokens(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in raw.split(['<', '>', ',', ' ']) {
        let token: String = part
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '.' | ':'))
            .collect();
        let token = token.trim_matches(['.', ':']).to_string();
        if token.is_empty() || token == "void" || token.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        out.push(token);
    }
    out
}

/// Every type name referenced by `ty`'s declaration surface:
/// extends/implements, member result/field types, parameter types.
#[must_use]
pub fn referenced_names(ty: &TypeDef) -> Vec<String> {
    let mut refs = Vec::new();
    if let Some(base) = &ty.base {
        push_tokens(&mut refs, base);
    }
    for base in &ty.interfaces {
        push_tokens(&mut refs, base);
    }
    for base in &ty.bases {
        push_tokens(&mut refs, base);
    }
    for member in &ty.members {
        if let Some(member_ty) = &member.ty {
            push_tokens(&mut refs, member_ty);
        }
        for param in &member.params {
            if let Some(param_ty) = &param.ty {
                push_tokens(&mut refs, param_ty);
            }
        }
        if member.kind == MemberKind::Field
            && let Some(default) = &member.default
        {
            for token in type_tokens(default) {
                // `new pkg.Class(...)` initializers reference a type.
                if default.contains(&format!("new {token}")) && !refs.contains(&token) {
                    refs.push(token);
                }
            }
        }
    }
    refs
}

fn push_tokens(refs: &mut Vec<String>, raw: &str) {
    for token in type_tokens(raw) {
        if !refs.contains(&token) {
            refs.push(token);
        }
    }
}
