//! Semantics: Symbol tables and diagnostics.

use ash_asc_parser::NodeId;
use ash_asc_parser::ast::UNNUMBERED_NODE;
use ash_asc_parser::diag::AscCode;
use ash_asc_parser::lexer::Span;
use std::collections::HashMap;

use super::core::Resolver;

/// Diagnostic severity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// A resolution diagnostic with the source it came from.
#[derive(Clone, Debug)]
pub struct Diagnostic {
    /// Source path passed to [`Resolver::add_source`].
    pub path: String,
    pub message: String,
    pub span: Span,
    pub severity: Severity,
    /// ASC code stamped at the emission site. Which warning family a
    /// diagnostic belongs to is decided by this code, never by `message`.
    pub code: AscCode,
}

impl Diagnostic {
    /// Message with the ` [at L:C]` trailer the CLI's block renderer
    /// requires (positioned blocks). Messages that already carry one
    /// (flow checks) are returned unchanged.
    #[must_use]
    pub fn message_with_position(&self) -> String {
        if self.message.contains(" [at ") {
            self.message.clone()
        } else {
            format!(
                "{}{}",
                self.message,
                super::util::position_trailer(&self.span)
            )
        }
    }
}

/// What a scope binding means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BindingKind {
    Var,
    Const,
    Param,
    Function,
    Class,
    Interface,
    Namespace,
    /// `import a.b.C`; `external` when the path has a known-player prefix.
    Import {
        path: String,
        external: bool,
    },
    /// A playerglobal / top-level builtin (`trace`, `Vector`, …).
    Builtin,
}

/// One name binding.
#[derive(Clone, Debug)]
pub struct Binding {
    pub kind: BindingKind,
    pub span: Span,
    /// Declaring node (per-file identity) for bindings recorded
    /// from a declaration; `UNNUMBERED_NODE` for builtins and
    /// other synthetic bindings without a unique node.
    pub node: NodeId,
    /// Static class member: lives in the class-object trait
    /// set, separate from instance traits (Java ASC uses
    /// distinct class/instance builders, so a static and an
    /// instance member may share a name without conflict).
    pub is_static: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ScopeId(pub usize);

/// Scope nesting. Blocks introduce no scope (see module docs).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScopeKind {
    Global,
    File,
    Package,
    Class,
    Function,
    /// `with (o) …`: every load inside resolves (members are dynamic).
    With,
}

#[derive(Debug)]
pub(crate) struct Scope {
    pub(crate) kind: ScopeKind,
    pub(crate) parent: Option<ScopeId>,
    /// Index into [`super::core::Resolver::files`] of the source that
    /// created this scope (`None` for the global scope). Lets
    /// `symbol_at` attribute a binding span to its own file.
    pub(crate) file: Option<usize>,
    /// Nearest enclosing package name (inherited at creation).
    pub(crate) package: Option<String>,
    pub(crate) names: HashMap<String, Binding>,
    /// Static class members by name (class scopes only;
    /// separate from instance members in `names`).
    pub(crate) static_names: HashMap<String, Binding>,
    /// `import a.b.*` visible in this scope.
    pub(crate) wildcards: Vec<WildcardImport>,
    /// Class name when this is a [`ScopeKind::Class`] scope (set by
    /// collection): lets check-time bare member access walk the enclosing
    /// class chain exactly like a `this.` receiver.
    pub(crate) class_name: Option<String>,
}

impl Scope {
    /// Binding for `name` in the map matching `is_static`
    /// (instance/package bindings when false).
    pub(crate) fn lookup(&self, name: &str, is_static: bool) -> Option<&Binding> {
        if is_static {
            self.static_names.get(name)
        } else {
            self.names.get(name)
        }
    }

    /// Either-kind binding for `name`, instance first
    /// (bare-name resolution preference).
    pub(crate) fn lookup_any(&self, name: &str) -> Option<&Binding> {
        self.names.get(name).or_else(|| self.static_names.get(name))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct WildcardImport {
    pub(crate) package: String,
    pub(crate) external: bool,
}

/// One class/interface/namespace entry in a package symbol table.
#[derive(Clone, Debug)]
pub struct ItemInfo {
    /// `package.Class`.
    pub fqname: String,
    /// Source index in [`Resolver::files`] that defined this entry.
    /// Same-name classes across files overwrite each other in the package
    /// table (last `add_source` wins); method checks only trust the entry
    /// from the use's own file (single-file compilation reality).
    pub file: usize,
    /// `extends` target (written type), classes only.
    pub base: Option<ash_asc_parser::ast::TypeRef>,
    /// `implements` targets, classes only.
    pub interfaces: Vec<ash_asc_parser::ast::TypeRef>,
    /// `extends` targets, interfaces only.
    pub bases: Vec<ash_asc_parser::ast::TypeRef>,
    /// Method/field names (classes) or method names (interfaces).
    pub members: HashMap<String, Span>,
    /// Per-trait namespace/access detail (inherited-slot matching).
    pub member_details: Vec<crate::typed::MemberDetail>,
    /// `true` for namespace entries (value/config live on the side table).
    pub is_namespace: bool,
    /// `true` for `dynamic public class …`: unknown members are silently
    /// accepted by the reference, so strict this-member checks skip it.
    pub is_dynamic: bool,
    /// `final class` (extending it is `Base class is final.`).
    pub is_final: bool,
    pub span: Span,
    /// Declaring node in `file`'s retained program: the identity
    /// editor lookup matches against, instead of the span above
    /// (which remains the fallback display position).
    pub node: NodeId,
}

impl ItemInfo {
    /// Sorted member names: the map's iteration order is
    /// per-process random and reaches generated-code trait order
    /// through `ClassView.members` consumers.
    #[must_use]
    pub fn sorted_member_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.members.keys().cloned().collect();
        names.sort();
        names
    }
}

/// Per-package class / interface / namespace symbol tables.
#[derive(Clone, Debug, Default)]
pub struct PackageSymbols {
    pub name: String,
    /// Class name → info. Mirrors the `findClass` side of `resolveInheritance`.
    pub classes: HashMap<String, ItemInfo>,
    /// Interface name → info.
    pub interfaces: HashMap<String, ItemInfo>,
    /// Namespace name → info (`is_namespace`).
    pub namespaces: HashMap<String, ItemInfo>,
    /// Top-level function names in the package → declaring
    /// `FunctionDef` node id (per-file identity).
    pub functions: HashMap<String, NodeId>,
    /// Top-level variable names in the package → declaring
    /// `VarDef` node id (per-file identity).
    pub variables: HashMap<String, NodeId>,
}

/// The finished resolution: symbol tables plus diagnostics.
#[derive(Debug)]
pub struct Resolution {
    pub packages: HashMap<String, PackageSymbols>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Resolution {
    /// Errors (unresolved imports and bases).
    pub fn errors(&self) -> impl std::iter::Iterator<Item = &Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
    }

    /// Warnings (bare names that resolve nowhere — open-world suspects).
    pub fn warnings(&self) -> impl std::iter::Iterator<Item = &Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Warning)
    }
}

impl Resolver {
    pub(crate) fn bind(&mut self, scope: ScopeId, name: &str, kind: BindingKind, span: Span) {
        self.bind_node(scope, name, kind, span, UNNUMBERED_NODE);
    }

    /// [`Self::bind`] with the declaring node's identity.
    pub(crate) fn bind_node(
        &mut self,
        scope: ScopeId,
        name: &str,
        kind: BindingKind,
        span: Span,
        node: NodeId,
    ) {
        self.bind_node_kind(scope, name, kind, span, node, false);
    }

    /// [`Self::bind_node`] with member kind: static class
    /// members bind in the scope's static map, separate
    /// from instance members.
    pub(crate) fn bind_node_kind(
        &mut self,
        scope: ScopeId,
        name: &str,
        kind: BindingKind,
        span: Span,
        node: NodeId,
        is_static: bool,
    ) {
        let binding = Binding {
            kind,
            span,
            node,
            is_static,
        };
        let s = &mut self.scopes[scope.0];
        if is_static {
            s.static_names.insert(name.to_string(), binding);
        } else {
            s.names.insert(name.to_string(), binding);
        }
    }
}
