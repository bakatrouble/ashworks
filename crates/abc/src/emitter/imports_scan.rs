//! Import-statement scanning (split from `namespaces`).

use std::collections::HashMap;

use asc_frontend::ast as A;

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
