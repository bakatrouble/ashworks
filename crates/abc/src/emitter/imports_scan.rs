//! Import-statement scanning (split from `namespaces`).

use std::collections::HashMap;

use asc_frontend::ast as A;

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
        for member in &c.members {
            if let A::Stmt::Import(import) = member
                && let Some((_, last)) = split_import(&import.path)
            {
                names.insert(last.to_string());
            }
        }
        names
    }
}

/// Split an explicit import path (`a.b.C`) into (`a.b`, `C`).
pub(super) fn split_import(path: &str) -> Option<(&str, &str)> {
    path.rfind('.').map(|i| (&path[..i], &path[i + 1..]))
}

/// Wildcard-import packages (`import pkg.*`) among script-level
/// statements, in source order.
pub(super) fn wildcard_imports(stmts: &[A::Stmt]) -> Vec<String> {
    let mut out = Vec::new();
    for stmt in stmts {
        if let A::Stmt::Import(import) = stmt
            && let Some(pkg) = import.path.strip_suffix(".*")
            && !out.iter().any(|p| p == pkg)
        {
            out.push(pkg.to_string());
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
        if let A::Stmt::Import(import) = stmt
            && !import.path.ends_with(".*")
            && split_import(&import.path).is_none()
        {
            out.insert(import.path.clone());
        }
    }
    out
}

/// Explicit (non-wildcard) imports among script-level statements.
pub(super) fn explicit_imports(stmts: &[A::Stmt]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for stmt in stmts {
        if let A::Stmt::Import(import) = stmt
            && !import.path.ends_with(".*")
            && let Some((_, last)) = split_import(&import.path)
        {
            out.entry(last.to_string())
                .or_insert_with(|| import.path.clone());
        }
    }
    out
}
