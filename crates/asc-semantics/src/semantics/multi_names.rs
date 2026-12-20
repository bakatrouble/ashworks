//! Semantics: unresolved MultiName harvest for the driver resolve phases.
//!
//! Java's sub-compilers hand the driver `MultiName`s (candidate namespace
//! URIs + local part) instead of resolved QNames: `InheritanceEvaluator`
//! builds inheritance MultiNames from the import list
//! (`InheritanceEvaluator.java:380-414`, candidates at `:67` start with
//! the global `""`), and `As3Compiler.transferDependencies` builds
//! namespace/type MultiNames from the flow analyzer's unresolved sets
//! (`As3Compiler.java:1155-1208`). `CompilerAPI.resolveMultiName` then
//! promotes each MultiName against the symbol table
//! (`CompilerAPI.java:3878-3960`).
//!
//! This harvest mirrors that split for the port: every base / qualifier /
//! use-directive / type use that is not already bound in-file contributes
//! its candidate namespaces here, and the flex-compiler-core driver
//! resolves them in its `resolveInheritance` / `resolveNamespace` /
//! `resolveType` phases. Uses bound to a same-file definition, a local,
//! or a builtin never enter an unresolved set (ASC only records
//! unresolved references; `InheritanceEvaluator.java:349-375` removes
//! self-definitions from the inheritance set).

use super::core::{Resolver, Use, UseKind};
use super::deps::DepKind;
use super::symbols::{BindingKind, ScopeKind};

/// One unresolved name use: its dependency category, the candidate
/// namespace URIs it may live under, and its local part. Mirrors one
/// `flex2.compiler.util.MultiName` entry in a `CompilationUnit`
/// dependency set (`CompilationUnit.java:176-188`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MultiNameUse {
    /// Dependency category (`i`/`n`/`s` via [`DepKind::code`]).
    pub kind: DepKind,
    /// Candidate namespace URIs (`MultiName.getNamespace()`).
    pub namespaces: Vec<String>,
    /// Local part (`MultiName.getLocalPart()`).
    pub local: String,
}

impl Resolver {
    /// Every base/qualifier/use-directive/type/value-load use that is
    /// not bound in-file, with its candidate namespaces — the port's
    /// analogue of the ASC unresolved sets `transferDependencies`
    /// consumes (`As3Compiler.java:1155-1208`, including the
    /// `rt_unresolved` → `unit.expressions` transfer at `:611`) and of
    /// `InheritanceEvaluator`'s import-list candidates
    /// (`InheritanceEvaluator.java:380-414`).
    /// Deduped by `(kind, namespaces, local)`, first occurrence wins
    /// (Java's sets dedup by the same key).
    #[must_use]
    pub fn multi_name_uses(&self) -> Vec<MultiNameUse> {
        let mut out: Vec<MultiNameUse> = Vec::new();
        for use_ in &self.uses {
            if !matches!(
                use_.kind,
                UseKind::Base
                    | UseKind::Qualifier
                    | UseKind::NamespaceQualifier
                    | UseKind::UseDirective
                    | UseKind::Type
                    | UseKind::Load
                    | UseKind::QualifiedLoad
            ) {
                continue;
            }
            let Some((namespaces, local)) = self.multi_name_candidates(use_) else {
                continue;
            };
            let candidate = MultiNameUse {
                kind: DepKind::for_use(use_.kind),
                namespaces,
                local,
            };
            if !out.contains(&candidate) {
                out.push(candidate);
            }
        }
        out
    }

    /// `(wildcard-import packages, explicit-import definitions)` for the
    /// strict-mode import prune — the port's analogue of
    /// `transferImportPackages` / `transferImportDefinitions`
    /// (`As3Compiler.java:1210-1244`, gated on strict at `:611-616`).
    #[must_use]
    pub fn import_statements(&self) -> (Vec<String>, Vec<String>) {
        let mut packages: Vec<String> = Vec::new();
        let mut definitions: Vec<String> = Vec::new();
        for import in &self.imports {
            if let Some(package) = import.path.wildcard_package() {
                let package = package.as_str().to_string();
                if !packages.contains(&package) {
                    packages.push(package);
                }
            } else {
                let dotted = import.path.to_string();
                if !definitions.contains(&dotted) {
                    definitions.push(dotted);
                }
            }
        }
        (packages, definitions)
    }

    /// Candidate namespaces + local part for one use, or `None` when the
    /// use is bound in-file (same-file definition, local, builtin) or
    /// sits inside a `with` body — none of which Java records as
    /// unresolved (`As3Compiler.java:1188-1204` skips resolved refs).
    fn multi_name_candidates(&self, use_: &Use) -> Option<(Vec<String>, String)> {
        if use_.path.contains('.') || use_.path.contains(':') {
            return dotted_candidates(&use_.path);
        }
        // Dynamic bodies resolve everything (`resolve_bare` returns at a
        // With scope, `deps.rs` step 1); record nothing there.
        let mut scope = use_.scope;
        loop {
            let scoped = &self.scopes[scope.0];
            if scoped.kind == ScopeKind::With {
                return None;
            }
            match scoped.parent {
                Some(parent) => scope = parent,
                None => break,
            }
        }
        match self.binding_scope_of(use_.scope, &use_.path) {
            // An explicit import pins the one candidate package
            // (`InheritanceEvaluator.getMultiName` qualified-import arm,
            // `InheritanceEvaluator.java:398-401`).
            Some((_, BindingKind::Import { path, .. })) => {
                let namespace = match path.rsplit_once('.') {
                    Some((package, _)) => package.to_string(),
                    None => String::new(),
                };
                Some((vec![namespace], use_.path.clone()))
            }
            // Same-file definitions, locals, and builtins are resolved
            // references: ASC never puts them in an unresolved set.
            Some(_) => None,
            // Unbound: every wildcard package in scope (innermost
            // first, as `resolve_bare` tries them), the file's own
            // package, and the global namespace — the candidate list
            // `InheritanceEvaluator` builds from its imports
            // (`InheritanceEvaluator.java:67,402-407`).
            None => Some((self.unbound_candidates(use_), use_.path.clone())),
        }
    }

    /// Wildcard packages (innermost scope first) + own package + global
    /// `""` for a bare unbound name.
    fn unbound_candidates(&self, use_: &Use) -> Vec<String> {
        let mut namespaces: Vec<String> = Vec::new();
        let mut scope = use_.scope;
        loop {
            let scoped = &self.scopes[scope.0];
            for wildcard in &scoped.wildcards {
                if !namespaces.contains(&wildcard.package) {
                    namespaces.push(wildcard.package.clone());
                }
            }
            match scoped.parent {
                Some(parent) => scope = parent,
                None => break,
            }
        }
        if let Some(package) = &self.scopes[use_.scope.0].package
            && !package.is_empty()
            && !namespaces.contains(package)
        {
            namespaces.push(package.clone());
        }
        if !namespaces.iter().any(String::is_empty) {
            namespaces.push(String::new());
        }
        namespaces
    }
}

/// `a.b.C` / `a.b:C` → candidates `["a.b"]`, local `C` (the dotted arm of
/// `InheritanceEvaluator.getMultiName`, `InheritanceEvaluator.java:393-397`;
/// `Vector.<T>` heads take the bare-name path like `resolve_dotted`).
fn dotted_candidates(path: &str) -> Option<(Vec<String>, String)> {
    let base_owned =
        ash_asc_parser::ast::TypeRef::from_printed(path, ash_asc_parser::lexer::Span::default())
            .head();
    let base = base_owned.as_str();
    if !base.contains('.') && !base.contains(':') {
        // `Vector.<T>` head: a bare name, handled by the caller only for
        // full paths; here the head alone carries no package candidate.
        return None;
    }
    let split = base.rfind('.').max(base.rfind(':'))?;
    let (namespace, local) = base.split_at(split);
    Some((vec![namespace.to_string()], local[1..].to_string()))
}
