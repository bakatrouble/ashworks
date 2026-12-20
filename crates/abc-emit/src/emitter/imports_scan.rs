//! Import-statement scanning (split from `namespaces`).

use std::collections::HashMap;

use ash_asc_parser::ast as A;

impl super::Emitter<'_> {
    /// Short names in this compilation that resolve to a class or
    /// interface definition: unit imports, same-compilation external
    /// classes, this unit's placeholder census, and class-body imports
    /// (the generated loader template imports inside the class body).
    /// Bare statements naming one of these are the constant-initializer
    /// references the reference backend drops from `$cinit`.
    pub(super) fn class_ref_names(&self, c: &A::ClassDef) -> std::collections::HashSet<String> {
        fn short(dotted: &str) -> String {
            dotted.rsplit('.').next().unwrap_or(dotted).to_string()
        }
        let mut names: std::collections::HashSet<String> =
            self.imports.explicit.keys().cloned().collect();
        names.extend(self.imports.bare_imports.iter().cloned());
        for dotted in self
            .ext_classes
            .bases
            .keys()
            .chain(self.ext_classes.members.keys())
            .chain(self.ext_classes.iface_bases.keys())
            .chain(self.ext_classes.dynamic.iter())
            .chain(self.ext_classes.interfaces.iter())
        {
            names.insert(short(dotted));
        }
        for dotted in &self.placeholders {
            names.insert(short(dotted));
        }
        for name in self.same_file.keys().chain(self.same_file_bases.keys()) {
            names.insert(short(name));
        }
        names.extend(self.same_file_interfaces.iter().map(|name| short(name)));
        if let Some(fact_names) = self.class_body_explicit_fact_names(c) {
            names.extend(fact_names);
        } else {
            for member in &c.members {
                if let A::StmtKind::Import(import) = &member.kind
                    && let Some(last) = explicit_short(import.path)
                {
                    names.insert(last);
                }
            }
        }
        names
    }

    /// Merge a class body's own `import` statements into the active
    /// import scope: explicit imports shadow package-level ones (the
    /// innermost scope wins, as in the semantics resolver), wildcard
    /// packages precede package-level wildcards (innermost first),
    /// undotted imports join the bare set.
    pub(super) fn merge_class_member_imports(&mut self, c: &A::ClassDef) {
        if self
            .active_facts
            .as_ref()
            .is_some_and(|f| f.imports.is_some())
        {
            self.merge_class_member_import_facts(c);
            return;
        }
        let mut wildcards: Vec<String> = Vec::new();
        for m in &c.members {
            let A::StmtKind::Import(import) = &m.kind else {
                continue;
            };
            if let Some(pkg) = import.path.wildcard_package() {
                let pkg = pkg.as_str();
                if !wildcards.iter().any(|p| p == pkg) {
                    wildcards.push(pkg.to_string());
                }
            } else if let Some(last) = explicit_short(import.path) {
                self.imports.explicit.insert(last, import.path.to_string());
            } else {
                self.imports.bare_imports.insert(import.path.to_string());
            }
        }
        if wildcards.is_empty() {
            return;
        }
        let mut merged = wildcards;
        for p in &self.imports.wildcard_packages {
            if !merged.contains(p) {
                merged.push(p.clone());
            }
        }
        self.imports.wildcard_packages = merged;
    }
}

/// Short (local) name of an explicit (dotted, non-wildcard)
/// import path (`a.b.C` → `C`); `None` for wildcards and bare
/// top-level imports.
pub(super) fn explicit_short(path: A::ImportPath) -> Option<String> {
    path.named()
        .filter(|q| !q.package.is_unnamed())
        .map(|q| q.local().as_str().to_string())
}

/// Wildcard-import packages (`import pkg.*`) among script-level
/// statements, in source order.
pub(super) fn wildcard_imports(stmts: &[A::Stmt]) -> Vec<String> {
    let mut out = Vec::new();
    for stmt in stmts {
        if let A::StmtKind::Import(import) = &stmt.kind
            && let Some(pkg) = import.path.wildcard_package()
            && !out.iter().any(|p| p == pkg.as_str())
        {
            out.push(pkg.as_str().to_string());
        }
    }
    out
}

/// Undotted imports (`import Bar;`) among script-level statements:
/// short names explicit resolution skips (same-package), retained for
/// class-name census consumers.
pub(super) fn bare_imports(stmts: &[A::Stmt]) -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    for stmt in stmts {
        if let A::StmtKind::Import(import) = &stmt.kind
            && !import.path.is_wildcard()
            && explicit_short(import.path).is_none()
        {
            out.insert(import.path.to_string());
        }
    }
    out
}

/// Explicit (non-wildcard) imports among script-level statements.
pub(super) fn explicit_imports(stmts: &[A::Stmt]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for stmt in stmts {
        if let A::StmtKind::Import(import) = &stmt.kind
            && !import.path.is_wildcard()
            && let Some(last) = explicit_short(import.path)
        {
            out.entry(last).or_insert_with(|| import.path.to_string());
        }
    }
    out
}

/// Pick the candidate in package `pkg` named `short`, else the
/// candidate in the first wildcard-imported package (in import
/// order) declaring `short`, else the unique candidate (`None` when
/// ambiguous). The wildcard arm mirrors the reference import frame
/// (`FlowAnalyzer.processImports`, `FlowAnalyzer.java:2547-2582`):
/// a bare name defined by a wildcard-imported package resolves
/// there ahead of unrelated same-short-name types elsewhere.
pub(super) fn pick_dotted_wild(
    cands: Vec<String>,
    pkg: &str,
    short: &str,
    wildcards: &[String],
) -> Option<String> {
    fn in_pkg(cand: &str, pkg: &str, short: &str) -> bool {
        cand.rsplit_once('.')
            .is_some_and(|(p, s)| p == pkg && s == short)
    }
    if let Some(cand) = cands.iter().find(|c| in_pkg(c, pkg, short)) {
        return Some(cand.clone());
    }
    for w in wildcards {
        if let Some(cand) = cands.iter().find(|c| in_pkg(c, w, short)) {
            return Some(cand.clone());
        }
    }
    if cands.len() == 1 {
        return cands.into_iter().next();
    }
    None
}
