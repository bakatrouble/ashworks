//! Namespace side-table facts for the lowering (emitter
//! facts residuals S0).
//!
//! The emitter's `user_namespaces` / `namespace_values` /
//! `class_ns_defs` tables (`abc-emit` `index.rs`) were the one part
//! of the index with no semantic fact yet: the emitter re-walked the
//! AST at index time. These facts publish the same definitions so
//! the emitter builds the tables from facts instead. The tables are
//! purely syntactic (like the import facts), so the projection walks
//! the retained programs in the emitter's own index order —
//! outside-`package` statements first, then package items, per
//! file — and consumers apply the same first-wins inserts the scan
//! did (`namespace_values` per name; class-body defs per class and
//! per dotted name).

use ash_asc_parser::NodeId;
use ash_asc_parser::ast::{Attrs, Expr, ExprKind, Modifiers, PackageItem, Stmt, StmtKind};
use ash_asc_parser::lexer::Span;
use serde::Serialize;
use std::collections::HashMap;

use crate::semantics::Resolver;

/// One top-level `namespace` definition in the unit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NamespaceFact {
    /// Source path passed to `add_source`.
    pub file: String,
    /// The namespace short name.
    pub name: String,
    /// String-literal initializer URI (direct `Str` value only,
    /// mirroring the emitter scan); `None` for absent or
    /// non-literal initializers.
    pub uri_literal: Option<String>,
    /// Defining package uri (`""` for the default package and for
    /// outside-`package` definitions).
    pub pkg_uri: String,
    pub span: Span,
}

/// ABC namespace kind of a class-body namespace definition's
/// default value (mirrors the emitter's pool kind bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum NsDefKind {
    /// Plain `Namespace(uri)` (string-literal initializer).
    Namespace,
    /// `PackageInternal` default (`<class>/<name>` family).
    PackageInternal,
}

/// One class-body `namespace` definition with its resolved default
/// `(kind, uri)` — the rows of the emitter's `class_ns_defs` table
/// for one class, in member order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NsDefFact {
    pub name: String,
    pub kind: NsDefKind,
    pub uri: String,
}

/// Namespace-default for a class-body namespace definition,
/// mirroring the emitter's `ns_def_default` (`abc-emit`
/// `emitter/decls.rs`): a string-literal initializer → plain
/// `Namespace` with that URI; no initializer → `PackageInternal`
/// named after the class (`<class>/<name>`, private →
/// `<class>/private:<name>`, internal → `<class>/<pkg>:<name>` with
/// the pkg segment dropped at root); a non-literal initializer →
/// `None` (the slot fallback shape carries no static default).
pub(crate) fn ns_def_fact(
    attrs: &Attrs,
    pkg_uri: &str,
    class: &str,
    name: &str,
    value: Option<&Expr>,
) -> Option<NsDefFact> {
    if let Some(e) = value {
        return match &e.kind {
            ExprKind::Str(uri) => Some(NsDefFact {
                name: name.to_string(),
                kind: NsDefKind::Namespace,
                uri: uri.clone(),
            }),
            _ => None,
        };
    }
    let base = if pkg_uri.is_empty() {
        class.to_string()
    } else {
        format!("{pkg_uri}:{class}")
    };
    let suffix = if attrs.has_modifier(Modifiers::PRIVATE) {
        format!("private:{name}")
    } else if attrs.has_modifier(Modifiers::PUBLIC) || pkg_uri.is_empty() {
        name.to_string()
    } else {
        format!("{pkg_uri}:{name}")
    };
    Some(NsDefFact {
        name: name.to_string(),
        kind: NsDefKind::PackageInternal,
        uri: format!("{base}/{suffix}"),
    })
}

/// Call `f(stmt, pkg_uri)` for every top-level statement of `prog`
/// in emitter-index order: outside-`package` statements under `""`
/// first, then package items in source order.
fn walk_top_level(prog: &ash_asc_parser::ast::Program, mut f: impl FnMut(&Stmt, &str)) {
    for stmt in &prog.statements {
        f(stmt, "");
    }
    for pkg in &prog.packages {
        let uri = pkg.name.unwrap_or_default();
        for item in &pkg.items {
            if let PackageItem::Stmt(stmt) = item {
                f(stmt, &uri);
            }
        }
    }
}

impl Resolver {
    /// Namespace facts for every source added so far, in
    /// emitter-index order (per file: outside-`package` definitions
    /// first). Pure syntactic projection of the top-level
    /// `namespace` definitions.
    #[must_use]
    pub(crate) fn namespace_facts(&self) -> Vec<NamespaceFact> {
        let mut out = Vec::new();
        for (file, prog) in self.programs.iter().enumerate() {
            walk_top_level(prog, |stmt, pkg_uri| {
                if let StmtKind::NamespaceDef {
                    name, value, span, ..
                } = &stmt.kind
                {
                    out.push(NamespaceFact {
                        file: self.files[file].clone(),
                        name: name.to_string(),
                        uri_literal: match value.as_ref().map(|e| &e.kind) {
                            Some(ExprKind::Str(uri)) => Some(uri.clone()),
                            _ => None,
                        },
                        pkg_uri: pkg_uri.to_string(),
                        span: *span,
                    });
                }
            });
        }
        out
    }

    /// Class-body namespace defaults keyed by `(file, ClassDef
    /// node id)` for every top-level class (the `class_ns_defs`
    /// rows [`crate::typed::ClassFact::ns_defs`] carries). Nested
    /// classes are excluded, exactly like the emitter index.
    #[must_use]
    pub(crate) fn top_level_class_ns_defs(&self) -> HashMap<(usize, NodeId), Vec<NsDefFact>> {
        let mut out: HashMap<(usize, NodeId), Vec<NsDefFact>> = HashMap::new();
        for (file, prog) in self.programs.iter().enumerate() {
            walk_top_level(prog, |stmt, pkg_uri| {
                let StmtKind::Class(c) = &stmt.kind else {
                    return;
                };
                let mut defs: Vec<NsDefFact> = Vec::new();
                for m in &c.members {
                    if let StmtKind::NamespaceDef {
                        attrs, name, value, ..
                    } = &m.kind
                        && let Some(fact) =
                            ns_def_fact(attrs, pkg_uri, &c.name, name, value.as_ref())
                    {
                        defs.push(fact);
                    }
                }
                out.insert((file, c.id), defs);
            });
        }
        out
    }
}
