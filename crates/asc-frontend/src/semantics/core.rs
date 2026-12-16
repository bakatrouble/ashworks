//! Semantics: Resolver core types, constants, and trait impls.

use super::symbols::{Binding, BindingKind, Diagnostic, PackageSymbols, Scope, ScopeId, ScopeKind};
use crate::lexer::Span;
use std::collections::{HashMap, HashSet};

/// What a recorded name use means for diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UseKind {
    /// Bare-identifier load (warning when unresolved).
    Load,
    /// Type name (warning when unresolved).
    Type,
    /// `extends` / `implements` name (error when unresolved).
    Base,
    /// `ns::` / `@ns::` qualifier (warning when unresolved).
    Qualifier,
    /// Namespace qualifier on an expression (`ns::name`, `ns::[expr]`).
    /// Resolved on the analysis side by
    /// `FlowAnalyzer.evaluate(QualifiedIdentifierNode)`
    /// (`FlowAnalyzer.java:225-370`); an unresolvable user namespace is
    /// the reference `kError_UndefinedNamespace` (id 1043, "Undefined
    /// namespace."), not the open-world qualifier warning. Kept distinct
    /// from [`UseKind::Qualifier`] (definition attributes) so the two
    /// diagnostic paths stay faithful. Both map to the `n`-kind dependency.
    NamespaceQualifier,
    /// `use namespace N;` directive (error when unresolved:
    /// `kError_UndefinedNamespace`, "Namespace was not found or is not a
    /// compile-time constant.").
    UseDirective,
    /// Bare-identifier call callee (`f(args)`). Mirrors the
    /// `CallExpressionNode` strict check in `ConstantEvaluator`: an
    /// unresolvable callee is `kError_Strict_PlainUndefinedMethod`
    /// ("Call to a possibly undefined method %s.", id 1180) — an error,
    /// not a warning. UpperCamel callees stay warnings when nothing binds
    /// the name (they may be off-path sibling types acting as casts — the
    /// open-world rule); a broken-import binding proves the name is not a
    /// type, so it errors like any other call.
    BareCall,
    /// `new X(args)` — the callee is checked like a bare call (see
    /// [`UseKind::BareCall`]). `new`-targets used to stay [`UseKind::Load`]
    /// (the reference reports those through its type path); treating the
    /// callee as a call closes the gap for the lowering, which needs every
    /// constructed type as a call site.
    NewCall,
    /// `recv.method(args)` where the receiver has a known static type.
    /// Mirrors `kError_Strict_UndefinedMethod` ("Call to a possibly
    /// undefined method %s through a reference with static type %s.",
    /// id 1061). Receivers whose type is unknowable (dynamic values,
    /// inherited members, off-path types) stay silent.
    MethodCall,
    /// Explicit-`this` member read/write (`this.x`, `this.x = 1`) at
    /// direct-method depth. Mirrors
    /// `kError_Strict_UndefinedProperty` phrasing ("Access of possibly
    /// undefined property %s through a reference with static type %s."):
    /// the strict member check the reference applies to typed receivers.
    /// Nested closures and script level stay silent (the reference
    /// resolves `this` through the scope set there), as do dynamic
    /// classes — both guards live in `method_resolves` / collection.
    MemberAccess,
    /// Bare-identifier call receiver (`Helper` in `Helper.run()`).
    /// Diagnostics match [`UseKind::Load`], but the reference records no
    /// dependency edge here: the receiver never triggers source discovery
    /// (a static-call-only sibling is neither linked nor even parsed —
    /// verified by direct reference runs), so resolution stays silent.
    CallBase,
    /// Fully-qualified value reference (`spark.skins.spark.ApplicationSkin`
    /// with a non-local head). A dependency when the dotted name is a known
    /// definition; silent when it is not (a package path or a member read).
    QualifiedLoad,
    /// Bare assignment target (`s = …`) that resolved nowhere at
    /// collection time. Mirrors the `ConstantEvaluator`
    /// member-expression strict check for `SetExpressionNode`
    /// selectors (`ConstantEvaluator.java:1307-1316`): in strict
    /// mode an unresolved target is `kError_UnfoundProperty`
    /// (1120), re-resolved at finish so hoisted declarations count.
    AssignTarget,
    /// Compound assignment target (`s += …`): the reference
    /// evaluates the target as both a load and a set, reporting
    /// the undefined-property error twice at the same span
    /// (reference-verified).
    AssignTargetCompound,
    /// Member assignment target (`recv.prop = …`, compound forms
    /// included) with a statically-shaped receiver chain. Mirrors
    /// the `SetExpressionNode` read-only check
    /// (`ConstantEvaluator.java:973-1004`): under static semantics a
    /// set whose slot is absent but whose get slot exists is
    /// `kError_PropertyIsReadOnly` (1059). The receiver is resolved
    /// at check time (see `assign_readonly.rs`); unknowable or
    /// dynamic receivers stay silent, mirroring the slot lookup.
    AssignMember,
}

/// Check-time classification of a bare-name receiver (see
/// [`Receiver::Local`]).
#[derive(Clone, Debug)]
pub(crate) enum ReceiverLink {
    /// A class/interface binding: check the named class's chain.
    Class(String),
    /// A `var`/`param`/`const` with a class type: check the type's chain.
    Type(String),
    /// Dynamic (untyped, builtin, function value, unbound, broken import):
    /// silent, mirroring the `isDynamic` guard.
    Dynamic,
}

/// One inheritance-chain step for [`Resolver::chain_has_or_unknown`].
#[derive(Clone, Debug)]
pub(crate) struct ChainLink {
    pub(crate) members: Vec<String>,
    /// A class's `extends` base, or an interface's `extends` list
    /// (printed type forms, dotted when qualified).
    pub(crate) parents: Vec<String>,
}

/// Head of a printed type: strips `.<…>` apply-type args
/// (`Vector.<int>` → `Vector`).
pub(crate) fn type_head(ty: &str) -> &str {
    ty.split_once(".<").map_or(ty, |(head, _)| head)
}

/// A statically-known call receiver, resolved at check time against
/// the finished package tables (and, when provided, the shared cross-unit
/// tables — see [`Resolver::finish_with_catalog`]).
#[derive(Clone, Debug)]
pub(crate) enum Receiver {
    /// `this.method()` in class `class_name` (scope where it appeared).
    This { scope: ScopeId, class_name: String },
    /// `KnownClass.method()` — simple name; looked up in the package
    /// tables (same package first, then any package) plus the shared
    /// tables. This also covers explicit-import bindings (`Utils.check()`).
    Class(String),
    /// Bare `w.method()` where `w` is a lexical name: resolved at check
    /// time, when every binding exists. A `var`/`param`/`const` binding with
    /// a declared (or flow-narrowed) class type behaves like
    /// [`Receiver::Class`] of that type; a class/interface binding behaves
    /// like [`Receiver::Class`] of the name itself; anything else (dynamic
    /// values, function values, unbound names) is unknowable and silent,
    /// mirroring the `isDynamic` guard.
    Local { scope: ScopeId, name: String },
    /// A member read off another receiver (`a.b.prop = …` assignment
    /// targets): the base type of a further segment is that member's
    /// declared value type, resolved at check time in
    /// `assign_readonly.rs`. Only assignment-target recording builds
    /// these; call/member-access checks treat them as unknowable.
    Member {
        scope: ScopeId,
        base: Box<Receiver>,
        name: String,
    },
}

#[derive(Debug)]
pub(crate) struct Use {
    /// Full dotted path (`flash.utils.Foo`) or bare name.
    pub(crate) path: String,
    pub(crate) span: Span,
    pub(crate) scope: ScopeId,
    pub(crate) kind: UseKind,
    /// Set for [`UseKind::MethodCall`], [`UseKind::MemberAccess`], and
    /// [`UseKind::AssignMember`]: the statically-known receiver.
    /// `None` for bare calls and all other use kinds.
    pub(crate) receiver: Option<Receiver>,
    pub(crate) file: usize,
}

#[derive(Debug)]
pub(crate) struct ImportUse {
    pub(crate) path: String,
    pub(crate) wildcard: bool,
    /// Separator-dot span for the reference `(line): col:` import position
    /// (`None` for undotted paths — those keep the position-free shape).
    pub(crate) dot: Option<Span>,
    pub(crate) span: Span,
    pub(crate) file: usize,
}

/// Class context for `this`-receiver calls: the innermost enclosing class
/// name (empty stack at script/package level).
#[derive(Clone, Debug)]
pub(crate) struct ClassCtx {
    pub(crate) name: String,
}

/// Builds scopes and symbol tables over any number of sources, then
/// resolves. Mirrors `FlowAnalyzer` fa_part1 + `resolveInheritance`.
#[derive(Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "strict/wildcard-strict/closed-world/generated are independent resolution modes, not a state machine"
)]
pub struct Resolver {
    pub(crate) scopes: Vec<Scope>,
    pub(crate) packages: HashMap<String, PackageSymbols>,
    pub(crate) files: Vec<String>,
    pub(crate) imports: Vec<ImportUse>,
    pub(crate) uses: Vec<Use>,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) enclosing: Vec<ClassCtx>,
    /// Enclosing function return types, innermost last (`None` untyped):
    /// `return <value>;` inside `void` is `Return value must be undefined.`
    /// (Java `FlowAnalyzer` return check, same-file shape).
    pub(crate) fn_returns: Vec<Option<String>>,
    /// Declared annotation per bound name (`(scope, name)` → printed type,
    /// `*` when absent). Covers `var`/`const` bindings, function parameters,
    /// and `catch` parameters. Mirrors the declared-type half of the
    /// `FlowAnalyzer` frames the `ConstantEvaluator` reads for
    /// `kError_Strict_UndefinedMethod` receivers.
    pub(crate) decl_types: HashMap<(ScopeId, String), String>,
    /// Flow-narrowed type per bound name: assignments of `new C(…)` (or a
    /// typed local) refine an absent/`*` declaration to `C`; a declared
    /// (non-`*`) annotation always wins.
    pub(crate) flow_types: HashMap<(ScopeId, String), String>,
    /// First-declaration order for the lowering ([`crate::typed::VarType`]).
    pub(crate) var_order: Vec<(usize, ScopeId, String)>,
    /// First function declaration per (scope, name, namespace, getter,
    /// setter): the name span each duplicate diagnostic compares against.
    /// Populated by [`Resolver::check_dup_function`]; class member
    /// pre-binds share the same nodes, so same-span revisits never report.
    pub(crate) func_decls: HashMap<(ScopeId, String, String, bool, bool), Span>,
    /// Sloppy-mode globals created by bare assignments (`x = 1` with no
    /// declaration): hoisted references, not duplicates, so
    /// [`Resolver::check_dup_var`] skips them.
    pub(crate) implicit_globals: HashSet<(ScopeId, String)>,
    /// `compiler.strict` (ASC `-strict`): undefined calls are errors;
    /// off, only the type-table error remains. Off by default so the
    /// single-file spike resolver keeps its open-world shape.
    pub(crate) strict: bool,
    /// Generated-unit wildcard strictness: external wildcard imports
    /// (`flash.display.*` in MXML-generated classes) resolve only
    /// through the finish-time catalog instead of short-circuiting
    /// every bare name. The reference ASC resolves wildcard imports
    /// against the real package tables, so undefined script loads
    /// error even though the generated imports are wildcarded.
    pub(crate) wildcard_strict: bool,
    /// Closed world: a definition catalog was supplied to
    /// `finish_with_catalog`. Unknown type names are then the reference
    /// `kError_UnknownType` (1046) error; without a catalog the resolver
    /// cannot tell an off-path sibling type from a truly unknown one,
    /// so type uses stay open-world warnings.
    pub(crate) closed_world: bool,
    /// Generated-unit mode (MXML-generated classes, loaders, styles):
    /// the port's generated sources reference framework types by
    /// dotted name (`mx.core.IVisualElement` field types) where the
    /// reference templates import them instead, so catalog-known
    /// external dotted chains are in scope here — and only here
    /// (hand-written sources keep the strict per-file import rule).
    pub(crate) generated: bool,
    /// Spans of bare identifiers used as the base of a member expression
    /// (`(file, offset)`). Java folds a dotted qualifier head into a
    /// qualified identifier (`NodeFactory.java:1328-1387`), so it is never a
    /// standalone package value; only bare package *values* reach
    /// `ConstantEvaluator`'s `kError_IllegalPackageReference` check.
    pub(crate) member_bases: HashSet<(usize, usize)>,
    /// Retained programs for finish-time expression walks (binary
    /// operand coercions mirror `ConstantEvaluator` analyze passes,
    /// which run over the finished tree).
    pub(crate) programs: Vec<crate::ast::Program>,
    /// Class-level `var`/`const` definitions for the inherited-conflict
    /// check (`FlowAnalyzer.java:3324-3448`).
    pub(crate) class_vars: Vec<super::inherit_provider::ClassVarRec>,
    /// Byte ranges of class-member `var`/`const` initializers
    /// (`(file, start, end, statement_offset)`): the reference evaluates a member
    /// initializer twice (`ConstantEvaluator.java:2636` + `:3611`), so
    /// error diagnostics inside these ranges duplicate at finish. The
    /// duplication unit is the whole `VariableDefinitionNode` (one `var`
    /// statement): the second evaluation re-emits that statement's diagnostics
    /// as a block (`:2580-2587` feeding `:3611`), which the log adapter's
    /// last-message-per-line dedup (`AbstractSyntaxTreeLogAdapter.java:88-119`)
    /// collapses per statement — same-line statements once each, a comma list twice.
    pub(crate) member_init_ranges: Vec<(usize, usize, usize, usize)>,
    /// Spans of error diagnostics the instance-initializer evaluation
    /// does not re-emit (the binding evaluation's
    /// `IncompatibleDefaultValue` and its paired instance-init
    /// coercion): excluded from the member-init duplication above.
    pub(crate) no_dup_spans: Vec<Span>,
    /// User-namespace definitions by `(package, name)` → URI string
    /// (literal values; the qualified-name default for valueless
    /// declarations). Source trait matching keys user namespaces by
    /// URI identity (`NamespaceValue` interning), not by defining
    /// package — see `inherit_provider::Provider::normalize_user_ns`.
    pub(crate) namespace_uris: HashMap<(String, String), String>,
    /// Per-file snapshots of `namespace_uris` (aligned with
    /// `files`): two files in one package may define the same
    /// namespace name with different URIs, and each file's trait
    /// views must normalize against its own definition.
    pub(crate) namespace_uris_by_file: Vec<HashMap<(String, String), String>>,
}

/// Import path prefixes that live outside the source path (playerglobal,
/// framework, air). Anything else must resolve against the sources.
pub(crate) const EXTERNAL_PREFIXES: &[&str] = &[
    "flash.",
    "__AS3__.",
    "__AS3__::",
    "mx.",
    "spark.",
    "fl.",
    "air.",
];

pub(crate) fn is_external(path: &str) -> bool {
    EXTERNAL_PREFIXES.iter().any(|p| path.starts_with(p))
}

/// A bare identifier that names a well-known external package (`mx` for
/// `mx.*`, `spark` for `spark.*`, …). Nested member collection records
/// `mx.preloaders.Foo` as a plain load of the head `mx`, so the dotted
/// `is_external` rule never sees it; this lets the head resolve the same
/// way (framework/air/playerglobal packages live outside the source
/// path and need no catalog seed).
pub(crate) fn is_external_head(name: &str) -> bool {
    EXTERNAL_PREFIXES
        .iter()
        .any(|p| p.trim_end_matches(['.', ':']) == name)
}

/// Split `a.b.C` into (`a.b`, `C`).
pub(crate) fn split_dotted(path: &str) -> Option<(&str, &str)> {
    path.rfind('.').map(|i| (&path[..i], &path[i + 1..]))
}

impl Resolver {
    /// Empty resolver with the playerglobal / top-level builtins bound in
    /// the global scope.
    #[must_use]
    pub fn new() -> Self {
        let mut global = Scope {
            kind: ScopeKind::Global,
            parent: None,
            file: None,
            package: None,
            names: HashMap::new(),
            wildcards: Vec::new(),
            class_name: None,
        };
        for name in super::util::BUILTINS {
            global.names.insert(
                name.to_string(),
                Binding {
                    kind: BindingKind::Builtin,
                    span: Span::default(),
                },
            );
        }
        Self {
            scopes: vec![global],
            packages: HashMap::new(),
            files: Vec::new(),
            imports: Vec::new(),
            uses: Vec::new(),
            diagnostics: Vec::new(),
            enclosing: Vec::new(),
            fn_returns: Vec::new(),
            decl_types: HashMap::new(),
            flow_types: HashMap::new(),
            var_order: Vec::new(),
            func_decls: HashMap::new(),
            implicit_globals: HashSet::new(),
            strict: false,
            wildcard_strict: false,
            closed_world: false,
            generated: false,
            member_bases: HashSet::new(),
            programs: Vec::new(),
            class_vars: Vec::new(),
            member_init_ranges: Vec::new(),
            no_dup_spans: Vec::new(),
            namespace_uris: HashMap::new(),
            namespace_uris_by_file: Vec::new(),
        }
    }

    /// Enable `-strict` (undefined-call) errors.
    pub fn set_strict(&mut self, strict: bool) {
        self.strict = strict;
    }

    /// Generated-unit mode: wildcard imports resolve through the
    /// catalog only (see `wildcard_strict`).
    pub fn set_wildcard_strict(&mut self, strict: bool) {
        self.wildcard_strict = strict;
    }

    /// Generated-unit mode: catalog-known external dotted chains are
    /// in scope without imports (see `generated`).
    pub fn set_generated(&mut self, generated: bool) {
        self.generated = generated;
    }
}

impl Default for Resolver {
    fn default() -> Self {
        Self::new()
    }
}
