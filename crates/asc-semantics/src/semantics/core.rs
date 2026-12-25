//! Semantics: Resolver core types, constants, and trait impls.

use super::import_use::ImportUse;
pub(crate) use super::member_details::FileImports;
use super::super_context::{FnCtx, SuperPos};
use super::symbols::{Binding, BindingKind, Diagnostic, PackageSymbols, Scope, ScopeId, ScopeKind};
use ash_asc_parser::NodeId;
use ash_asc_parser::{
    Symbol,
    ast::{QNameRef, TypeRef},
    lexer::Span,
};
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
    /// Namespace qualifier (`ns::name`): unresolved user namespace is
    /// `kError_UndefinedNamespace` (1043, `FlowAnalyzer.java:225-370`).
    NamespaceQualifier,
    /// `use namespace N;` directive (unresolved: `kError_UndefinedNamespace`).
    UseDirective,
    /// Bare-identifier call callee (`f(args)`): unresolvable is
    /// `kError_Strict_PlainUndefinedMethod` (1180); unbound UpperCamel
    /// callees stay open-world warnings (possible sibling-type casts).
    BareCall,
    /// `new X(args)`: callee is checked like a bare call.
    NewCall,
    /// `recv.method(args)` with a known static receiver type
    /// (`kError_Strict_UndefinedMethod`, id 1061); unknowable receivers stay silent.
    MethodCall,
    /// General member load (`recv.prop`): GET-branch slot check (`ConstantEvaluator.java:800-820`).
    LoadMember,
    /// Explicit-`this` member read/write at direct-method depth
    /// (strict undefined-property phrasing); nested closures stay silent.
    MemberAccess,
    /// Explicit-`this` plain-store target (`this.x = …`): store-side
    /// strict check without GET evaluation (setter-only traits pass).
    StoreMemberAccess,
    /// Bare-identifier call receiver (`Helper` in `Helper.run()`):
    /// diagnostics match [`UseKind::Load`], no dependency edge.
    CallBase,
    /// Fully-qualified value reference: a dependency when the dotted
    /// name is known; silent otherwise (a package path or member read).
    QualifiedLoad,
    /// Bare assignment target (`s = …`) unresolved at collection:
    /// strict check `kError_UnfoundProperty` (1120,
    /// `ConstantEvaluator.java:1307-1316`), re-resolved at finish.
    AssignTarget,
    /// Compound assignment target (`s += …`): load+set, reporting
    /// the undefined-property error twice (reference-verified).
    AssignTargetCompound,
    /// Member assignment target (`recv.prop = …`): read-only slot check
    /// (`ConstantEvaluator.java:973-1004`); unknowable/dynamic silent.
    AssignMember,
    /// `++`/`--` operand: invalid-increment check (`:1453-1500`).
    IncrementOperand,
    DecrementOperand,
    /// A `super` expression in a rejected context (1006,
    /// `FlowAnalyzer.java:5791-5802`; see `super_context.rs`).
    SuperExpression,
    /// A `super(...)` statement outside a direct constructor (1007).
    SuperStatement,
    /// Direct `as`/`is`/`instanceof` type operand (config-cast
    /// interception in `check_use`; other shapes fall to `Type`).
    CastAs,
    CastIs,
    CastInstanceOf,
}

/// Check-time classification of a bare-name receiver (see
/// [`Receiver::Local`]).
#[derive(Clone, Debug)]
pub(crate) enum ReceiverLink {
    /// A class/interface binding: check the named class's chain.
    Class(QNameRef),
    /// A `var`/`param`/`const` with a class type: check the type's chain.
    Type(TypeRef),
    /// Dynamic (untyped, builtin, unbound): silent (`isDynamic` guard).
    Dynamic,
}

/// One inheritance-chain step for [`Resolver::chain_has_or_unknown`].
#[derive(Clone, Debug)]
pub(crate) struct ChainLink {
    pub(crate) members: Vec<Symbol>,
    /// `extends` base / interface `extends` list (written types).
    pub(crate) parents: Vec<TypeRef>,
}

/// A statically-known call receiver, resolved at check time against
/// the finished package tables (and, when provided, the shared cross-unit
/// tables — see [`Resolver::finish_with_catalog`]).
#[derive(Clone, Debug)]
pub(crate) enum Receiver {
    /// `this.method()` in class `class_name` (scope where it appeared).
    This {
        scope: ScopeId,
        class_name: Symbol,
    },
    /// `KnownClass.method()` — simple name; looked up in the package
    /// tables (same package first, then any package) plus the shared
    /// tables. This also covers explicit-import bindings (`Utils.check()`).
    Class(QNameRef),
    Cast(TypeRef),
    StaticClass(QNameRef),
    Super {
        scope: ScopeId,
        class_name: Symbol,
    },
    /// Bare `w.method()` where `w` is a lexical name: resolved at check
    /// time, when every binding exists. A `var`/`param`/`const` binding with
    /// a declared (or flow-narrowed) class type behaves like
    /// [`Receiver::Class`] of that type; a class/interface binding behaves
    /// like [`Receiver::Class`] of the name itself; anything else (dynamic
    /// values, function values, unbound names) is unknowable and silent,
    /// mirroring the `isDynamic` guard.
    Local {
        scope: ScopeId,
        name: Symbol,
    },
    /// A member read off another receiver (`a.b.prop = …` assignment
    /// targets): the base type of a further segment is that member's
    /// declared value type, resolved at check time in
    /// `assign_readonly.rs`. Only assignment-target recording builds
    /// these; call/member-access checks treat them as unknowable.
    Member {
        scope: ScopeId,
        base: Box<Receiver>,
        name: Symbol,
    },
}

#[derive(Debug)]
pub(crate) struct Use {
    /// Full dotted path (`flash.utils.Foo`) or bare name.
    pub(crate) path: String,
    pub(crate) span: Span,
    pub(crate) scope: ScopeId,
    pub(crate) kind: UseKind,
    /// Set for [`UseKind::MethodCall`], [`UseKind::MemberAccess`],
    /// [`UseKind::LoadMember`], and [`UseKind::AssignMember`]: the
    /// statically-known receiver; `None` otherwise.
    pub(crate) receiver: Option<Receiver>,
    pub(crate) file: usize,
    /// Originating expression node for load uses from an identifier
    /// or member chain (the [`Resolver::member_bases`] identity).
    /// `None` for name-only/synthetic uses; those never match.
    pub(crate) node: Option<NodeId>,
}

/// Class context for `this`-receiver calls: the innermost enclosing class
/// name (empty stack at script/package level).
#[derive(Clone, Debug)]
pub(crate) struct ClassCtx {
    pub(crate) name: Symbol,
}

/// Duplicate-function lookup key: `(scope, name, namespace,
/// getter, setter)` — a name lookup within a scope.
pub(crate) type FuncDeclKey = (ScopeId, Symbol, String, bool, bool, bool);

/// Builds scopes and symbol tables over any number of sources, then
/// resolves. Mirrors `FlowAnalyzer` fa_part1 + `resolveInheritance`.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "strict/wildcard-strict/closed-world/generated are independent resolution modes, not a state machine"
)]
pub struct Resolver {
    pub(crate) scopes: Vec<Scope>,
    pub(crate) packages: HashMap<String, PackageSymbols>,
    pub(crate) files: Vec<String>,
    pub(crate) imports: Vec<ImportUse>,
    pub(crate) uses: Vec<Use>,
    /// Lookup-only uses (resolved assign targets; finish/deps never iterate these).
    pub(crate) lookup_uses: Vec<Use>,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) enclosing: Vec<ClassCtx>,
    /// Enclosing function return types, innermost last (`None` untyped):
    /// `return <value>;` inside `void` is `Return value must be undefined.`
    /// (Java `FlowAnalyzer` return check, same-file shape).
    pub(crate) fn_returns: Vec<Option<TypeRef>>,
    /// Enclosing-function contexts for the `super`-context check.
    pub(crate) fn_ctxs: Vec<FnCtx>,
    /// Current `super`-head collection position (see `SuperPos`).
    pub(crate) super_pos: SuperPos,
    /// Null-initialized `const` bindings (1168/1188 gate). Keyed by
    /// `(scope, name)`: a name lookup within a scope (S3/S4), not a
    /// node identity — stores query it by the target's name.
    pub(crate) const_null_inits: HashSet<(ScopeId, Symbol)>,
    /// Declared annotation per bound name (`(scope, name)` → written
    /// type, `*` when absent): `var`/`const`, parameters, `catch`.
    /// Name lookup (S3/S4), queried by name from arbitrary uses.
    pub(crate) decl_types: HashMap<(ScopeId, Symbol), TypeRef>,
    /// Flow-narrowed type per bound name (name lookup, as above):
    /// `new C(…)` assignments refine an absent/`*` declaration to
    /// `C`; declared annotations always win.
    pub(crate) flow_types: HashMap<(ScopeId, Symbol), TypeRef>,
    /// First-declaration order for the lowering ([`crate::typed::VarType`]).
    pub(crate) var_order: Vec<(usize, ScopeId, Symbol)>,
    /// First function declaration per (scope, name, namespace, getter,
    /// setter) — a name lookup within a scope — keyed to its declaring
    /// node `(file, NodeId)`; same-node revisits never report.
    pub(crate) func_decls: HashMap<FuncDeclKey, (usize, NodeId)>,
    /// Nodes already carrying a collect-time duplicate-function
    /// error, for the inherit-override pass.
    pub(crate) dup_func_nodes: HashSet<(usize, NodeId)>,
    /// Sloppy-mode globals created by bare assignments (`x = 1` with
    /// no declaration): hoisted references, not duplicates, so
    /// [`Resolver::check_dup_var`] skips them. Name lookup (S3/S4).
    pub(crate) implicit_globals: HashSet<(ScopeId, Symbol)>,
    /// `compiler.strict` (ASC `-strict`): undefined calls are errors;
    /// off, only the type-table error remains. Off by default so the
    /// single-file resolver keeps its open-world shape.
    pub(crate) strict: bool,
    /// Folded `-define` const types for cast interception.
    pub(crate) config_cast_types: HashMap<(String, String), &'static str>,
    /// Generated-unit wildcard strictness: external wildcard
    /// imports resolve only through the finish-time catalog, so
    /// undefined script loads error as in the reference.
    pub(crate) wildcard_strict: bool,
    /// Closed world: a catalog was supplied to `finish_with_catalog`,
    /// so unknown type names are `kError_UnknownType` (1046) errors;
    /// without one, type uses stay open-world warnings.
    pub(crate) closed_world: bool,
    /// Generated-unit mode (MXML-generated classes, loaders, styles):
    /// catalog-known external dotted chains are in scope here — and
    /// only here (hand-written sources keep the per-file import rule).
    pub(crate) generated: bool,
    /// Generated-source mode: catalog-known dotted chains are in scope
    /// without imports (builder-resolved names in companion units).
    pub(crate) dotted_catalog: bool,
    /// Member-expression-base identifiers: dense per-file tables
    /// indexed by [`NodeId`] (index 0 never set); Java folds those
    /// heads into qualified identifiers (`NodeFactory.java:1328-1387`).
    pub(crate) member_bases: Vec<Vec<bool>>,
    /// Retained programs for finish-time expression walks (binary
    /// operand coercions mirror `ConstantEvaluator` analyze passes,
    /// which run over the finished tree).
    pub(crate) programs: Vec<ash_asc_parser::ast::Program>,
    /// Class-level `var`/`const` definitions for the inherited-conflict
    /// check (`FlowAnalyzer.java:3324-3448`).
    pub(crate) class_vars: Vec<super::inherit_provider::ClassVarRec>,
    /// Every class/interface definition as collected (facts
    /// source; see `inherit_provider::ClassNodeRec`).
    pub(crate) class_nodes: Vec<super::inherit_provider::ClassNodeRec>,
    /// Class-member `var`/`const` initializers keyed by node
    /// (see `dup_init.rs`): the reference evaluates a member
    /// initializer twice (`ConstantEvaluator.java:2636` + `:3611`).
    pub(crate) member_init_ranges: Vec<super::dup_init::MemberInitRange>,
    /// Initializer nodes whose error diagnostics the
    /// instance-initializer evaluation does not re-emit (the binding
    /// evaluation's `IncompatibleDefaultValue` and its paired
    /// instance-init coercion), keyed by `(file, NodeId)`.
    pub(crate) no_dup_inits: HashSet<(usize, NodeId)>,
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
    /// Per-file import scope: user-namespace words resolve through it.
    pub(crate) explicit_imports_by_file: Vec<FileImports>,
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
            static_names: HashMap::new(),
            wildcards: Vec::new(),
            class_name: None,
        };
        for name in super::util::BUILTINS {
            global.names.insert(
                name.to_string(),
                Binding {
                    kind: BindingKind::Builtin,
                    span: Span::default(),
                    node: ash_asc_parser::ast::UNNUMBERED_NODE,
                    is_static: false,
                },
            );
        }
        Self {
            scopes: vec![global],
            packages: HashMap::new(),
            files: Vec::new(),
            imports: Vec::new(),
            uses: Vec::new(),
            lookup_uses: Vec::new(),
            diagnostics: Vec::new(),
            enclosing: Vec::new(),
            fn_returns: Vec::new(),
            fn_ctxs: Vec::new(),
            super_pos: SuperPos::default(),
            const_null_inits: HashSet::new(),
            decl_types: HashMap::new(),
            flow_types: HashMap::new(),
            var_order: Vec::new(),
            func_decls: HashMap::new(),
            dup_func_nodes: HashSet::new(),
            implicit_globals: HashSet::new(),
            strict: false,
            config_cast_types: HashMap::new(),
            wildcard_strict: false,
            closed_world: false,
            generated: false,
            dotted_catalog: false,
            member_bases: Vec::new(),
            programs: Vec::new(),
            class_vars: Vec::new(),
            class_nodes: Vec::new(),
            member_init_ranges: Vec::new(),
            no_dup_inits: HashSet::new(),
            namespace_uris: HashMap::new(),
            namespace_uris_by_file: Vec::new(),
            explicit_imports_by_file: Vec::new(),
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

    /// Generated-source mode: both generated flags (see fields).
    pub fn set_generated_source(&mut self, generated: bool) {
        self.generated = generated;
        self.dotted_catalog = generated;
    }
}

impl Default for Resolver {
    fn default() -> Self {
        Self::new()
    }
}
