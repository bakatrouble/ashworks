//! Typed program information for the `flex-as3` lowering.
//!
//! **Public API v1 (2026-12-10) — the sibling `flex-as3` task codes against
//! this module, not against [`crate::semantics`] internals.**
//!
//! What the lowering needs and where it lives:
//!
//! | Need | API |
//! |---|---|
//! | Every call in the unit (bare `f(…)`, member `o.m(…)`, `new X(…)`) with its statically-known receiver type and resolved QName | [`Lowering::calls`] ([`CallSite`]) |
//! | Declared + flow-narrowed type of every variable/parameter (for `this`- and receiver-typed codegen) | [`Lowering::vars`] ([`VarType`]) |
//! | Per-use dependency QNames (`i`/`n`/`s`/`e`) | [`crate::semantics::Resolver::referenced_definitions`] |
//! | Every `import` statement with its lexical site (package / outside-package / class body) | [`Lowering::imports`] ([`ImportFact`]) |
//! | Every top-level `namespace` definition + class-body namespace defaults | [`Lowering::namespaces`] ([`NamespaceFact`]), [`ClassFact::ns_defs`] ([`NsDefFact`]) |
//! | Assignability (`is`/`as`/coerce insertion) | [`crate::type_lattice::is_assignable`] over any [`crate::type_lattice::ClassHierarchy`] |
//! | Cross-unit member/base lookup without touching SWC or driver tables | [`ClassCatalog`] (+ [`SharedTables`]) |
//! | Compiler-known top-level intrinsics (bare-call arity + lowering kind) | [`BUILTIN_CALLS`] / [`CallSite::builtin`] |
//!
//! Cross-unit flow (replaces per-unit isolation):
//!
//! 1. Resolve each compilation unit on its own (`add_source` once per unit).
//! 2. Merge every finished [`crate::semantics::Resolution`] into one
//!    [`SharedTables`] (a plain, driver-owned symbol table built through
//!    this trait boundary — this crate never reads SWC or driver tables).
//! 3. Re-check diagnostics with
//!    [`crate::semantics::Resolver::finish_with_catalog`] (or run the whole
//!    [`crate::semantics::Resolver::lowering`] pass) against the shared
//!    tables, so staged siblings and framework definitions resolve instead
//!    of warning.
//!
//! Stability: additive-only changes. New queries grow [`Lowering`]; existing
//! fields never change meaning. Severity rules (errors vs warnings) stay in
//! [`crate::semantics`]; this module only *reports*.

use ash_asc_parser::ast::TypeRef;
use ash_asc_parser::lexer::Span;
use ash_ids::QName;
use serde::Serialize;

/// How a call site invokes its callee.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum CallKind {
    /// `f(args)` — mirrors `kError_Strict_PlainUndefinedMethod` (id 1180).
    Bare,
    /// `recv.m(args)` with a statically-known receiver — mirrors
    /// `kError_Strict_UndefinedMethod` (id 1061).
    Method,
    /// `new X(args)` — the callee is checked like a bare call (an unknown
    /// lowercase `X` errors; an unresolvable UpperCamel `X` warns as a
    /// possible off-path type, exactly like [`CallKind::Bare`]).
    New,
}

/// One call in the unit, in source order.
#[derive(Clone, Debug, Serialize)]
pub struct CallSite {
    /// Source path passed to `add_source`.
    pub file: String,
    /// Callee spelling (`f`, `m`, or `X`).
    pub name: String,
    pub span: Span,
    pub kind: CallKind,
    /// Statically-known receiver type (simple class name, e.g. `Widget`):
    /// `this`-calls report the enclosing class, `Known.method()` calls the
    /// class name, and `w.m()` calls the declared/flow type of `w`.
    /// Structured receiver type (written form; full dotted/applied
    /// path where [`Self::receiver_static`] keeps only the short
    /// name). `None` exactly when `receiver_static` is `None`.
    /// Added in; `receiver_static` is its derived string
    /// view and keeps its v1 meaning.
    pub receiver_ty: Option<TypeRef>,
    /// `None` when the receiver is dynamic (unknown type, `*`, locals
    /// without annotations, `with`/filter bodies) — the lowering must emit
    /// the dynamic call shape there.
    pub receiver_static: Option<String>,
    /// Structured resolved definition name for [`CallKind::Bare`] and
    /// [`CallKind::New`] callees; the typed counterpart of
    /// `resolved_qname` (added).
    pub resolved: Option<QName>,
    /// Resolved definition QName (dotted) for [`CallKind::Bare`] and
    /// [`CallKind::New`] callees, via imports/wildcards/package/catalog.
    /// `None` when unresolvable (the diagnostic side already reported it).
    /// Derived from [`Self::resolved`]; v1 meaning unchanged.
    pub resolved_qname: Option<String>,
    /// Compiler-known intrinsic this bare call resolves to:
    /// [`BuiltinKind::Trace`] for `trace`, the [`BUILTIN_CALLS`] kind
    /// for fixed-arity globals/conversions, `None` for user-defined,
    /// shadowed, member, and `new` callees. Additive-only (v1 fields
    /// above unchanged).
    // `skip`: the stage-snapshot goldens stay byte-identical;
    // the kind is recomputable from `name` via `builtin_calls`.
    #[serde(skip)]
    pub builtin: Option<BuiltinKind>,
}

/// One variable/parameter/catch binding with its static types.
#[derive(Clone, Debug, Serialize)]
pub struct VarType {
    /// Source path passed to `add_source`.
    pub file: String,
    /// Binding name.
    pub name: String,
    /// Declared annotation (`*` when absent), printed form.
    /// Derived from [`Self::declared_ty`] (its head print form);
    /// v1 meaning unchanged.
    pub declared: String,
    /// Flow-narrowed type at the end of the unit walk: assignments of
    /// `new C(…)` (or another typed local) refine an absent/`*`
    /// declaration to `C`. A declared (non-`*`) annotation always wins.
    /// Derived from [`Self::flow_ty`] (its head print form).
    pub flow: String,
    /// Structured declared annotation (the source of truth behind
    /// [`Self::declared`]; added).
    pub declared_ty: TypeRef,
    /// Structured flow-narrowed type (behind [`Self::flow`]).
    pub flow_ty: TypeRef,
}

/// The typed facts for one unit: everything the lowering needs that is not
/// already in the AST.
///
/// `Serialize` exists for the stage-snapshot harness
/// (`golden-harness`): facts serialize in declaration order with no
/// maps, so the JSON form is byte-deterministic for a given input.
/// It is additive only, like the rest of this API.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Lowering {
    /// Every call site, in source order.
    pub calls: Vec<CallSite>,
    /// Every variable/parameter/catch binding, in first-declaration order.
    pub vars: Vec<VarType>,
    /// Every `import` statement, in collection (source) order
    /// (additive — empty for units without imports).
    /// Serialized only when non-empty so import-free units keep
    /// their stage-snapshot shape.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<ImportFact>,
    /// Every class/interface definition in the unit, in
    /// emitter-index order (additive — empty for units
    /// defining none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<ClassFact>,
    /// Every top-level `namespace` definition in the unit, in
    /// emitter-index order (additive — empty for units
    /// defining none). Serialized only when non-empty so
    /// namespace-free units keep their stage-snapshot shape.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub namespaces: Vec<NamespaceFact>,
    /// Every identifier-like name the unit references (bare
    /// identifiers, qualified names, type-expression heads in full
    /// and short form), sorted and deduped (additive —
    /// empty for reference-free units). The forward-reference
    /// census the driver matches against other units' definitions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub referenced: Vec<QName>,
    /// Per-point declared-type facts for every identifier use
    /// (additive evidence — the emitter does not
    /// consume these yet). Empty for ident-free units.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ident_uses: Vec<IdentUse>,
}

impl Lowering {
    /// Calls with a statically-known receiver (typed codegen candidates).
    pub fn typed_calls(&self) -> impl Iterator<Item = &CallSite> {
        self.calls.iter().filter(|c| c.receiver_static.is_some())
    }

    /// Calls whose receiver is dynamic (dynamic call shape required).
    pub fn dynamic_calls(&self) -> impl Iterator<Item = &CallSite> {
        self.calls
            .iter()
            .filter(|c| c.kind == CallKind::Method && c.receiver_static.is_none())
    }
}

/// Namespace flavor of a member trait, mirroring the ASC `ObjectValue`
/// namespace kinds (`Context.java` NS_* ids) ABC traits carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NsKind {
    /// The public (empty-uri) namespace.
    Public,
    /// A class-private namespace (identity-scoped to one class).
    Private,
    /// A package-internal namespace (uri = package).
    Internal,
    /// A class-protected namespace (uri = `pkg:Class`).
    Protected,
    /// A class static-protected namespace (uri = `pkg:Class`).
    StaticProtected,
    /// Any other named namespace (interface namespaces carry the
    /// interface's colon QName as uri; user namespaces their uri).
    Custom,
}

/// One namespace a member trait is defined under, with the rendering the
/// reference `FlowAnalyzer` conflict message uses (`FlowAnalyzer.java:
/// 3366-3394`): an empty uri renders `public`, the private/internal/
/// protected kinds render their keyword, everything else renders the uri.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamespaceView {
    pub kind: NsKind,
    pub uri: String,
}

impl NamespaceView {
    /// The public namespace (empty uri).
    #[must_use]
    pub fn public() -> Self {
        Self {
            kind: NsKind::Public,
            uri: String::new(),
        }
    }

    /// The package-internal namespace for `package` (empty for the
    /// default package, which renders `public` like Java).
    #[must_use]
    pub fn internal(package: &str) -> Self {
        Self {
            kind: NsKind::Internal,
            uri: package.to_string(),
        }
    }

    /// The protected namespace of the class with colon QName `colon`.
    #[must_use]
    pub fn protected(colon: &str) -> Self {
        Self {
            kind: NsKind::Protected,
            uri: colon.to_string(),
        }
    }

    /// Reference rendering (`FlowAnalyzer.java:3372-3393`).
    #[must_use]
    pub fn render(&self) -> String {
        if self.uri.is_empty() {
            return "public".to_string();
        }
        match self.kind {
            NsKind::Private => "private".to_string(),
            NsKind::Internal => "internal".to_string(),
            NsKind::Protected => "protected".to_string(),
            NsKind::Public | NsKind::StaticProtected | NsKind::Custom => self.uri.clone(),
        }
    }
}

/// Access shape of one member trait for inherited-slot matching
/// (`FlowAnalyzer` variable-definition check, `hasNames` GET/SET kinds,
/// `ObjectValue.java:394`): a `var` reads and writes, a getter only
/// reads, a setter only writes, a method reads (implied GET name,
/// `Builder.java:511-518`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "get/set/method/static are distinct ABC trait kinds (ObjectValue.java:394), not a state machine"
)]
pub struct MemberDetail {
    pub name: String,
    /// Namespaces (ABC: one; interface-alias traits synthesized by the checker).
    pub namespaces: Vec<NamespaceView>,
    pub has_get: bool,
    pub has_set: bool,
    pub has_method: bool,
    pub is_static: bool,
    /// `const` data trait (vs getters' get-only shape).
    pub is_const: bool,
    /// `final` trait (slot final flag, `FlowAnalyzer.java:3795`).
    pub is_final: bool,
    /// Data slot (`var`/`const` trait) rather than a method or accessor:
    /// a getter+setter pair shares the get+set shape of a slot, so kind
    /// checks key on this (`FlowAnalyzer.java:3787`).
    pub is_data: bool,
    /// Declared parameter types (printed form; `*` untyped/rest); empty for fields/getters.
    pub param_types: Vec<String>,
    /// Declared value/return type (printed form); `None` unrecorded.
    pub value_type: Option<String>,
    /// Const trait initialized with literal `null` (`:935-967` gate).
    pub init_null: bool,
    /// Written attribute words in source order, keywords included
    /// (the user-namespace qualifier keeps its written short name;
    /// additive, — lets facts consumers reconstruct the
    /// member's `Attrs` exactly).
    pub attr_words: Vec<String>,
    /// Nested class/interface member (ABC trait kind Class;
    /// additive).
    pub is_class: bool,
}

/// One class/interface entry visible across units: the shape member checks
/// and assignability walks need. QNames are dotted (`pkg.Class`).
#[derive(Clone, Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "ABC class flags are independent"
)]
pub struct ClassView {
    pub qname: String,
    /// Direct superclass QName (dotted), for a class that declares one.
    pub base: Option<String>,
    /// Implemented/extended interface QNames (dotted).
    pub interfaces: Vec<String>,
    /// Method/field names.
    pub members: Vec<String>,
    /// Per-trait namespace/access detail for inherited-slot matching.
    /// Empty for name-only tables (inherited-conflict stays silent).
    pub member_details: Vec<MemberDetail>,
    /// Interface entry (its `interfaces` are the extended interfaces).
    pub is_interface: bool,
    /// `final class` (extending it is `Base class is final.`).
    pub is_final: bool,
    /// `dynamic class`: slot lookups resolve dynamically; missing-slot checks stay silent.
    pub is_dynamic: bool,
    /// Trait list is partial (synthesized `.mxml` surface): absence stays silent;
    /// listed-trait checks (getter-only, const) still fire.
    pub partial_traits: bool,
}

/// Cross-unit class table. Trait boundary: this crate never reads SWC or
/// driver tables; the driver implements this over its seeded symbol table
/// (which already holds every SWC definition plus every unit definition).
pub trait ClassCatalog {
    /// Full view for a dotted (or colon-form) QName, if known anywhere.
    fn class_view(&self, qname: &str) -> Option<ClassView>;

    /// Resolve `short` (simple class name) with a package hint: the hinted
    /// package first, then any package. The default walks [`Self::class_view`]
    /// over the hint — implementors with an index should override.
    fn resolve_class(&self, package_hint: Option<&str>, short: &str) -> Option<ClassView> {
        if let Some(pkg) = package_hint
            && !pkg.is_empty()
        {
            let qname = format!("{pkg}.{short}");
            if let Some(view) = self.class_view(&qname) {
                return Some(view);
            }
        }
        None
    }

    /// URI of the namespace definition whose simple name is `name`
    /// (library `const`/`namespace` script traits such as
    /// `flash.utils.flash_proxy`); `None` when unknown.
    fn namespace_uri_by_name(&self, _name: &str) -> Option<String> {
        None
    }
}

impl ClassCatalog for () {
    fn class_view(&self, _qname: &str) -> Option<ClassView> {
        None
    }
}

pub mod builtin_calls;
pub mod classes;
pub mod ident_uses;
mod ident_walk;
mod ident_walk_expr;
mod ident_walk_seed;
mod ident_walk_stmt;
pub mod imports;
pub mod namespaces;
pub mod referenced;
pub mod tables;

pub use builtin_calls::{BUILTIN_CALLS, BuiltinCall, BuiltinKind};
pub use classes::{ClassFact, MemberFact, MemberFactKind};
pub use ident_uses::{IdentSite, IdentUse};
pub use imports::{ImportContext, ImportFact, ImportFactKind};
pub use namespaces::{NamespaceFact, NsDefFact, NsDefKind};
pub use tables::SharedTables;
