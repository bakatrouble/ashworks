//! Semantics: position → symbol lookup for editor features.
//!
//! [`Resolver::symbol_at`] answers "what does the name at this byte
//! offset in this source refer to (or declare)?" from the tables the
//! resolver already collected: scope bindings (locals, parameters,
//! class members, same-file declarations), recorded uses (loads,
//! calls, types, bases, method calls, `this.` accesses), and the
//! per-package symbol tables (cross-file classes, interfaces,
//! namespaces, and top-level functions/variables; see
//! `lookup_item` for those paths).
//!
//! Containment is inclusive at both ends of a name span
//! (`start <= offset <= end` for non-empty spans): an editor cursor
//! sits between characters, so the position just after a name still
//! counts as on the name.
//!
//! Boundaries (all honest `None`, never guesses):
//!
//! - Names bound only in the global builtin scope return a
//!   [`BindingKind::Builtin`] hit whose span is zero (builtins have
//!   no source declaration here).
//! - An import whose target is not among the added sources (an
//!   external/SWC symbol) resolves to the import binding itself;
//!   its span is the import statement's path in the importing file.
//! - `with` bodies and filter predicates are dynamic: loads there
//!   resolve to `None` unless a real outer binding exists.
//! - Plain member reads on non-`this` receivers (`w.prop`) record
//!   no use in collection (see `collect_expr`'s `Member` arm), so
//!   only the receiver name itself resolves there; method calls
//!   (`w.run()`) and `this.prop` accesses do resolve.

use super::core::{Resolver, Use};
use super::symbols::{BindingKind, ScopeId};
use crate::lexer::Span;

/// One resolved symbol for a declaration or use at a source offset.
#[derive(Clone, Debug, PartialEq)]
pub struct SymbolHit {
    /// The name as written (local part for qualified names).
    pub name: String,
    /// What the binding means. [`BindingKind::Import`] hits are only
    /// returned when the import target is not among the resolver's
    /// sources; resolvable imports report the target's kind.
    pub kind: BindingKind,
    /// Declaration span of the name (the name token where the AST
    /// recorded one). Zero-width for builtins.
    pub span: Span,
    /// Path of the file declaring the symbol, exactly as passed to
    /// [`Resolver::add_source`].
    pub file: String,
    /// Declared type (printed form, `*` when unannotated) for
    /// `var`/`const`/parameter/catch bindings known to the resolver;
    /// `None` for other kinds and for package-table member hits.
    pub declared_type: Option<String>,
}

/// `true` when `offset` is on `span` (see module docs for the
/// inclusive-end rule). Zero-length spans never contain a position.
pub(super) fn contains(span: Span, offset: usize) -> bool {
    span.len > 0 && offset >= span.offset && offset <= span.end()
}

impl Resolver {
    /// Resolve the symbol at `offset` in the source added under
    /// `path`, whether the position is a declaration name or a use.
    /// Call before [`Resolver::finish`] (which consumes the
    /// resolver); resolution needs no diagnostic pass.
    ///
    /// `None` when the path was never added, the position is not on
    /// any recorded declaration or use, or the name resolves to no
    /// known binding (see module docs for the exact boundaries).
    #[must_use]
    pub fn symbol_at(&self, path: &str, offset: usize) -> Option<SymbolHit> {
        let file = self.files.iter().position(|f| f == path)?;
        self.decl_at(file, offset)
            .or_else(|| self.use_at(file, offset))
    }

    /// Declaration-site lookup: the binding whose name span covers
    /// `offset` in a scope belonging to `file`.
    pub(super) fn decl_at(&self, file: usize, offset: usize) -> Option<SymbolHit> {
        let mut best: Option<(usize, SymbolHit)> = None;
        for (index, scope) in self.scopes.iter().enumerate() {
            if scope.file != Some(file) {
                continue;
            }
            for (name, binding) in &scope.names {
                if contains(binding.span, offset)
                    && best.as_ref().is_none_or(|(len, _)| binding.span.len < *len)
                {
                    let hit = if let BindingKind::Import { path, .. } = &binding.kind {
                        self.qname_hit(path)
                            .unwrap_or_else(|| self.binding_hit(name, ScopeId(index), file))
                    } else {
                        self.binding_hit(name, ScopeId(index), file)
                    };
                    best = Some((binding.span.len, hit));
                }
            }
        }
        best.map(|(_, hit)| hit)
    }

    /// Use-site lookup: the recorded use covering `offset` in `file`,
    /// resolved through receivers, scope bindings, imports, the
    /// same-package tables, then wildcard imports.
    pub(super) fn use_at(&self, file: usize, offset: usize) -> Option<SymbolHit> {
        let found = self
            .uses
            .iter()
            .filter(|u| u.file == file && contains(u.span, offset))
            .min_by_key(|u| u.span.len)?;
        if found.receiver.is_some() {
            return self.member_use_hit(found);
        }
        if found.path.contains('.') || found.path.contains(':') {
            return self.dotted_use_hit(found);
        }
        if let Some((bscope, kind)) = self.binding_scope_of(found.scope, &found.path) {
            if let BindingKind::Import { path, .. } = &kind {
                return Some(
                    self.qname_hit(path)
                        .unwrap_or_else(|| self.binding_hit(&found.path, bscope, file)),
                );
            }
            return Some(self.binding_hit(&found.path, bscope, file));
        }
        self.package_use_hit(found)
    }

    /// Hit for a same-file scope binding (span/kind straight from
    /// the scope table; `file` is the use's/declaration's file,
    /// which is the binding's own file for every non-global scope).
    pub(super) fn binding_hit(&self, name: &str, scope: ScopeId, file: usize) -> SymbolHit {
        let binding = self.scopes[scope.0].names.get(name);
        let (kind, span) = binding.map_or_else(
            || (BindingKind::Builtin, Span::default()),
            |b| (b.kind.clone(), b.span),
        );
        SymbolHit {
            name: name.to_string(),
            kind,
            span,
            file: self.files.get(file).cloned().unwrap_or_default(),
            declared_type: self.decl_types.get(&(scope, name.to_string())).cloned(),
        }
    }

    /// Same-package then wildcard-import fallback for a bare name
    /// with no scope binding.
    pub(super) fn package_use_hit(&self, use_: &Use) -> Option<SymbolHit> {
        let own = self.scopes[use_.scope.0]
            .package
            .clone()
            .unwrap_or_default();
        if let Some(hit) = self.package_named_hit(&own, &use_.path) {
            return Some(hit);
        }
        let mut scope = Some(use_.scope);
        while let Some(id) = scope {
            for wildcard in &self.scopes[id.0].wildcards {
                if let Some(hit) = self.package_named_hit(&wildcard.package, &use_.path) {
                    return Some(hit);
                }
            }
            scope = self.scopes[id.0].parent;
        }
        None
    }
}
