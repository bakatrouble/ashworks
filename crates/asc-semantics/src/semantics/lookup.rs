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

use super::core::{Resolver, Use, UseKind};
use super::symbols::{BindingKind, ScopeId};
use ash_asc_parser::lexer::Span;
use std::collections::HashSet;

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

/// Coarse syntactic context of the name seeding a
/// [`Resolver::symbols_in_scope_at`] lookup: which completion
/// family (if any) the position belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeContext {
    /// A value is expected (`x`, `f(…)`, `return x`, assignment
    /// target): bare identifiers in scope are candidates.
    Value,
    /// A type name is expected (`var x: T`, `new T(…)`, a cast):
    /// type names in scope are candidates.
    Type,
    /// The offset is on a declaration name itself: no completion
    /// family applies (the name is being defined, not used).
    Declaration,
    /// A member name after a receiver (`recv.name`): neither
    /// bare scope symbols nor types apply.
    Member,
    /// Any other recorded use (qualified names, `use namespace`,
    /// `super` in a rejected context, …): no completion family.
    Other,
}

/// The symbols visible at one position (see
/// [`Resolver::symbols_in_scope_at`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ScopeSymbols {
    /// Context of the use (or declaration) at the seed offset.
    pub context: ScopeContext,
    /// Visible bindings, innermost scope first (names sorted
    /// within a scope/package), shadowed names already resolved
    /// in favor of the innermost binding. Builtins are excluded:
    /// they have no source declaration to offer.
    pub symbols: Vec<SymbolHit>,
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
        self.decl_at_scoped(file, offset).map(|(_, hit)| hit)
    }

    /// Like [`Self::decl_at`], keeping the owning scope id.
    fn decl_at_scoped(&self, file: usize, offset: usize) -> Option<(ScopeId, SymbolHit)> {
        let mut best: Option<(usize, ScopeId, SymbolHit)> = None;
        for (index, scope) in self.scopes.iter().enumerate() {
            if scope.file != Some(file) {
                continue;
            }
            for (name, binding) in &scope.names {
                if contains(binding.span, offset)
                    && best
                        .as_ref()
                        .is_none_or(|(len, _, _)| binding.span.len < *len)
                {
                    let hit = if let BindingKind::Import { path, .. } = &binding.kind {
                        self.qname_hit(path)
                            .unwrap_or_else(|| self.binding_hit(name, ScopeId(index), file))
                    } else {
                        self.binding_hit(name, ScopeId(index), file)
                    };
                    best = Some((binding.span.len, ScopeId(index), hit));
                }
            }
        }
        best.map(|(_, scope, hit)| (scope, hit))
    }

    /// Every name visible at `offset` in the source added under
    /// `path` (see [`ScopeSymbols`]): the seed is the declaration
    /// or recorded use covering the offset (the same inclusive
    /// containment [`Self::symbol_at`] uses), its scope chain is
    /// walked innermost-first with shadowing applied, then the
    /// seed scope's package table and wildcard-imported packages
    /// follow (the precedence [`Self::package_use_hit`] uses).
    /// Call before [`Resolver::finish`], like `symbol_at`.
    ///
    /// `None` when the path was never added or no declaration/use
    /// covers the offset (punctuation, strings, comments). An
    /// empty `symbols` with `Some` context is a position that is
    /// in scope but has nothing visible beyond builtins.
    #[must_use]
    pub fn symbols_in_scope_at(&self, path: &str, offset: usize) -> Option<ScopeSymbols> {
        let file = self.files.iter().position(|f| f == path)?;
        let (seed, context) = if let Some((scope, _)) = self.decl_at_scoped(file, offset) {
            (scope, ScopeContext::Declaration)
        } else {
            let use_ = self
                .uses
                .iter()
                .chain(self.lookup_uses.iter())
                .filter(|u| u.file == file && contains(u.span, offset))
                .min_by_key(|u| u.span.len)?;
            (use_.scope, context_of(use_.kind))
        };
        let mut offered: HashSet<String> = HashSet::new();
        let mut symbols = Vec::new();
        let mut wildcards: Vec<String> = Vec::new();
        let mut current = Some(seed);
        while let Some(id) = current {
            let scope = &self.scopes[id.0];
            let binding_file = scope.file.unwrap_or(file);
            let mut names: Vec<&String> = scope.names.keys().collect();
            names.extend(scope.static_names.keys());
            names.sort();
            names.dedup();
            for name in names {
                if offered.contains(name) {
                    continue;
                }
                let Some(binding) = scope.lookup_any(name) else {
                    continue;
                };
                if matches!(binding.kind, BindingKind::Builtin) {
                    continue;
                }
                let hit = if let BindingKind::Import { path, .. } = &binding.kind {
                    self.qname_hit(path)
                        .unwrap_or_else(|| self.binding_hit(name, id, binding_file))
                } else {
                    self.binding_hit(name, id, binding_file)
                };
                offered.insert(name.clone());
                symbols.push(hit);
            }
            for wildcard in &scope.wildcards {
                if !wildcards.contains(&wildcard.package) {
                    wildcards.push(wildcard.package.clone());
                }
            }
            current = scope.parent;
        }
        let own_package = self.scopes[seed.0].package.clone().unwrap_or_default();
        let mut packages = vec![own_package];
        for wildcard in wildcards {
            if !packages.contains(&wildcard) {
                packages.push(wildcard);
            }
        }
        for package in &packages {
            self.extend_package_symbols(package, &mut offered, &mut symbols);
        }
        Some(ScopeSymbols { context, symbols })
    }

    /// Append one package table's visible entries (classes,
    /// interfaces, namespaces, top-level functions/variables, in
    /// that order, names sorted) skipping shadowed names.
    fn extend_package_symbols(
        &self,
        package: &str,
        offered: &mut HashSet<String>,
        out: &mut Vec<SymbolHit>,
    ) {
        let Some(symbols) = self.packages.get(package) else {
            return;
        };
        let mut names: Vec<&String> = symbols.classes.keys().collect();
        names.sort();
        for name in names {
            if offered.insert(name.clone())
                && let Some(hit) = self.item_hit(&symbols.classes[name], BindingKind::Class)
            {
                out.push(hit);
            }
        }
        let mut names: Vec<&String> = symbols.interfaces.keys().collect();
        names.sort();
        for name in names {
            if offered.insert(name.clone())
                && let Some(hit) = self.item_hit(&symbols.interfaces[name], BindingKind::Interface)
            {
                out.push(hit);
            }
        }
        let mut names: Vec<&String> = symbols.namespaces.keys().collect();
        names.sort();
        for name in names {
            if offered.insert(name.clone())
                && let Some(hit) = self.item_hit(&symbols.namespaces[name], BindingKind::Namespace)
            {
                out.push(hit);
            }
        }
        let mut names: Vec<&String> = symbols.functions.keys().collect();
        names.sort();
        for name in names {
            if offered.insert(name.clone())
                && let Some(hit) = self.top_level_hit(symbols.functions[name], name)
            {
                out.push(hit);
            }
        }
        let mut names: Vec<&String> = symbols.variables.keys().collect();
        names.sort();
        for name in names {
            if offered.insert(name.clone())
                && let Some(hit) = self.top_level_hit(symbols.variables[name], name)
            {
                out.push(hit);
            }
        }
    }

    /// Use-site lookup: the recorded use covering `offset` in `file`
    /// (lookup-only assign-target uses included, see
    /// `collect_assign`), resolved through receivers, scope
    /// bindings, imports, the same-package tables, then wildcard
    /// imports.
    pub(super) fn use_at(&self, file: usize, offset: usize) -> Option<SymbolHit> {
        let found = self
            .uses
            .iter()
            .chain(self.lookup_uses.iter())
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
        let binding = self.scopes[scope.0].lookup_any(name);
        let (kind, span) = binding.map_or_else(
            || (BindingKind::Builtin, Span::default()),
            |b| (b.kind.clone(), b.span),
        );
        SymbolHit {
            name: name.to_string(),
            kind,
            span,
            file: self.files.get(file).cloned().unwrap_or_default(),
            declared_type: self
                .decl_types
                .get(&(scope, ash_ids::Symbol::intern(name)))
                .map(ash_asc_parser::ast::TypeRef::head),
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

/// Coarse completion context of a recorded use (see
/// [`ScopeContext`]). Receiver-carrying kinds are the member
/// families by construction.
fn context_of(kind: UseKind) -> ScopeContext {
    match kind {
        UseKind::Load
        | UseKind::BareCall
        | UseKind::CallBase
        | UseKind::AssignTarget
        | UseKind::AssignTargetCompound
        | UseKind::IncrementOperand
        | UseKind::DecrementOperand => ScopeContext::Value,
        UseKind::Type
        | UseKind::Base
        | UseKind::NewCall
        | UseKind::CastAs
        | UseKind::CastIs
        | UseKind::CastInstanceOf => ScopeContext::Type,
        UseKind::MethodCall
        | UseKind::MemberAccess
        | UseKind::StoreMemberAccess
        | UseKind::LoadMember
        | UseKind::AssignMember => ScopeContext::Member,
        UseKind::Qualifier
        | UseKind::NamespaceQualifier
        | UseKind::UseDirective
        | UseKind::QualifiedLoad
        | UseKind::SuperExpression
        | UseKind::SuperStatement => ScopeContext::Other,
    }
}
