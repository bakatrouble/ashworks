//! Semantics: inherited-conflict view provider: local/catalog class
//! views, `InterfaceWalker` BFS, and interface-alias synthesis for
//! the 1152 check in `inherit_conflict.rs`.

use super::core::Resolver;
use super::util::accessor_name;
use crate::typed::{ClassCatalog, ClassView, MemberDetail, NamespaceView, NsKind};
use asc_parser::ast::{NodeId, Stmt, StmtKind};
use asc_parser::lexer::Span;
use flex_ids::QName;
use std::collections::HashMap;

/// One `var`/`const` binding of a class defined in a resolver source,
/// recorded for the inherited-conflict check
/// (`FlowAnalyzer.evaluate(VariableBindingNode)`, `FlowAnalyzer.java:
/// 3324-3448`).
#[derive(Clone, Debug)]
pub(crate) struct ClassVarRec {
    pub(crate) file: usize,
    pub(crate) name: String,
    pub(crate) package: String,
    pub(crate) base: Option<String>,
    pub(crate) base_span: Option<Span>,
    pub(crate) is_final: bool,
    pub(crate) interfaces: Vec<String>,
    pub(crate) vars: Vec<ClassVarBinding>,
    /// Function/getter/setter definitions, for the
    /// inherited-var-slot clash check (`FlowAnalyzer.java:3745-3895`).
    pub(crate) funcs: Vec<ClassFuncBinding>,
    pub(crate) own_members: Vec<(u32, MemberDetail)>,
}

/// One class-level `function` definition (method or accessor).
#[derive(Clone, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "getter/setter/static/ctor are independent definitional attributes mirroring FunctionDefinitionNode"
)]
pub(crate) struct ClassFuncBinding {
    pub(crate) name: String,
    /// Declaring `FunctionDef` node (per-file identity).
    pub(crate) node: NodeId,
    pub(crate) span: Span,
    pub(crate) attrs: asc_parser::ast::Attrs,
    pub(crate) is_getter: bool,
    pub(crate) is_setter: bool,
    pub(crate) is_static: bool,
    pub(crate) is_ctor: bool,
    /// Member-statement index in the class body (own-earlier trait
    /// matching for the override matrix).
    pub(crate) index: u32,
    /// Printed parameter types (`sig_param_types` encoding) for the
    /// signature/accessor-pair compares.
    pub(crate) param_types: Vec<String>,
    /// Printed return type for methods/getters.
    pub(crate) value_type: Option<String>,
    /// Accessor-pair diagnostic span (`ConstantEvaluator.java:2709-2711`:
    /// getter result type, setter parameter type).
    pub(crate) pair_span: Span,
}

/// One class-level `var`/`const` binding.
#[derive(Clone, Debug)]
pub(crate) struct ClassVarBinding {
    pub(crate) name: String,
    /// Declaring `VarBinding` node (per-file identity).
    pub(crate) node: NodeId,
    /// Enclosing `VarDef` statement node (per-file identity).
    pub(crate) stmt: NodeId,
    pub(crate) span: Span,
    pub(crate) attrs: asc_parser::ast::Attrs,
    pub(crate) is_static: bool,
    pub(crate) index: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum AccessKind {
    Get,
    Set,
}

#[derive(Clone, Debug)]
pub(crate) enum OpenEntry {
    Fixed(NamespaceView),
    Interface(String),
}

impl OpenEntry {
    pub(crate) fn render(&self) -> String {
        match self {
            Self::Fixed(ns) => ns.render(),
            Self::Interface(qname) => colon_qname(qname),
        }
    }

    /// Namespace identity to test against `obj`'s traits: the protected
    /// entry is replaced by the searched object's own protected
    /// namespace (`ObjectValue.java:437-465`).
    pub(crate) fn mapped_for(&self, obj: &ClassView) -> NamespaceView {
        match self {
            Self::Fixed(ns) if ns.kind == NsKind::Protected => {
                NamespaceView::protected(&colon_qname(&obj.qname))
            }
            Self::Fixed(ns) if ns.kind == NsKind::StaticProtected => NamespaceView {
                kind: NsKind::StaticProtected,
                uri: colon_qname(&obj.qname),
            },
            Self::Fixed(ns) => ns.clone(),
            Self::Interface(qname) => NamespaceView {
                kind: NsKind::Custom,
                uri: colon_qname(qname),
            },
        }
    }
}

pub(crate) fn colon_qname(dotted: &str) -> String {
    QName::parse_any(dotted).colon().to_string()
}

pub(crate) fn package_of(dotted: &str) -> String {
    QName::parse_dotted(dotted).package().as_str().to_string()
}

pub(crate) fn simple_of(dotted: &str) -> &str {
    QName::parse_dotted(dotted).local().as_str()
}

impl Provider<'_> {
    /// Normalize a source-side user-namespace view (`user:{package}:
    /// {name}` legacy key) to its defining URI when the definition
    /// is known to this resolver: namespace identity is by URI
    /// (`NamespaceValue` interning), so the same URI defined in two
    /// packages is one namespace, and ABC traits already carry the
    /// real URI. Unknown definitions keep the legacy key (same-package
    /// matching still works).
    pub(crate) fn normalize_user_ns(&self, view: &NamespaceView) -> NamespaceView {
        // Per-file definitions win when the caller pinned a file
        // (`ns_file`): two files in one package may define the same
        // name with different URIs. Trait details recorded at
        // collect time already carry real URIs and pass through.
        let per_file = self
            .ns_file
            .and_then(|f| self.resolver.namespace_uris_by_file.get(f));
        normalize_ns_with(view, per_file, &self.resolver.namespace_uris)
    }

    pub(crate) fn trait_matches(
        &self,
        detail: &MemberDetail,
        ns: &NamespaceView,
        kind: AccessKind,
        declaring: &str,
    ) -> bool {
        let wanted = self.normalize_user_ns(ns);
        if !detail
            .namespaces
            .iter()
            .any(|d| self.normalize_user_ns(d) == wanted)
        {
            return false;
        }
        trait_kind_matches(detail, kind, declaring)
    }
}

fn trait_kind_matches(detail: &MemberDetail, kind: AccessKind, declaring: &str) -> bool {
    match kind {
        AccessKind::Get => {
            detail.has_get
                // Methods carry an implied GET name (`Builder.java:
                // 511-518`), except the intrinsic `Object` methods,
                // which define no GET name (reference-verified:
                // `var toString` on an `Object` subclass is clean).
                || (detail.has_method && declaring != "Object")
        }
        AccessKind::Set => detail.has_set,
    }
}

/// View resolution over the resolver's own tables plus the finish-time
/// catalog, with per-run caching (catalog reads parse SWCs).
pub(crate) struct Provider<'a> {
    pub(crate) resolver: &'a Resolver,
    pub(crate) catalog: Option<&'a dyn ClassCatalog>,
    pub(crate) views: HashMap<String, Option<ClassView>>,
    pub(crate) walkers: HashMap<String, Vec<String>>,
    pub(crate) aliases: HashMap<(String, String, String, AccessKind), Option<String>>,
    /// File whose namespace definitions `normalize_user_ns` prefers
    /// (the subclass record being checked); `None` falls back to the
    /// compilation-wide map.
    pub(crate) ns_file: Option<usize>,
}

/// Normalize a legacy `user:{package}:{name}` view to its defining
/// URI from `primary` (per-file snapshot), falling back to
/// `fallback` (compilation-wide map). Non-user views and unknown
/// definitions pass through unchanged.
pub(crate) fn normalize_ns_with(
    view: &NamespaceView,
    primary: Option<&HashMap<(String, String), String>>,
    fallback: &HashMap<(String, String), String>,
) -> NamespaceView {
    if view.kind == NsKind::Custom
        && let Some(rest) = view.uri.strip_prefix("user:")
        && let Some((pkg, name)) = rest.rsplit_once(':')
    {
        let key = (pkg.to_string(), name.to_string());
        let uri = primary
            .and_then(|m| m.get(&key))
            .or_else(|| fallback.get(&key));
        if let Some(uri) = uri {
            return NamespaceView {
                kind: NsKind::Custom,
                uri: uri.clone(),
            };
        }
    }
    view.clone()
}

/// Member namespace for a source-defined class member (`FlowAnalyzer`
/// attribute evaluation, `FlowAnalyzer.java:3208-3247`): a user-namespace
/// qualifier keys by its defining package + name (identity within one
/// compilation), `private`/`protected` by the declaring class, explicit
/// `internal` and the no-attribute default by the package-internal
/// namespace, and `public` by the empty public namespace.
pub(crate) fn member_namespace_view(
    attrs: &asc_parser::ast::Attrs,
    package: &str,
    colon_qname: &str,
) -> NamespaceView {
    if let Some(user) = super::util::first_user_namespace_word(attrs) {
        return NamespaceView {
            kind: NsKind::Custom,
            uri: format!("user:{package}:{}", user.as_str()),
        };
    }
    if attrs.has_modifier(asc_parser::ast::Modifiers::PRIVATE) {
        NamespaceView {
            kind: NsKind::Private,
            uri: colon_qname.to_string(),
        }
    } else if attrs.has_modifier(asc_parser::ast::Modifiers::PROTECTED) {
        NamespaceView::protected(colon_qname)
    } else if attrs.has_modifier(asc_parser::ast::Modifiers::PUBLIC) {
        NamespaceView::public()
    } else {
        NamespaceView::internal(package)
    }
}

/// Printed parameter types for one signature, encoding the
/// `decl_styles` the argument checks need: `...` for the rest
/// parameter (always last), a `?` prefix for optional (defaulted)
/// parameters, `*` for untyped/`*`. Shared by every
/// `MemberDetail.param_types` producer and the coercion walk's
/// own signature tables.
pub(crate) fn sig_param_types(params: &[asc_parser::ast::Param]) -> Vec<String> {
    params
        .iter()
        .map(|p| {
            if p.rest {
                "...".to_string()
            } else {
                let ty =
                    p.ty.as_ref()
                        .map_or_else(|| "*".to_string(), asc_parser::ast::TypeRef::qualified);
                if p.default.is_some() {
                    format!("?{ty}")
                } else {
                    ty
                }
            }
        })
        .collect()
}

/// Trait detail for one class member statement. User-namespace
/// views normalize to their defining URI from the collecting
/// file's snapshot (`uris`), so later same-name definitions in
/// other files cannot rewrite this trait's identity.
pub(crate) fn member_details_of(
    stmt: &Stmt,
    package: &str,
    colon_qname: &str,
    uris: &HashMap<(String, String), String>,
) -> Vec<MemberDetail> {
    match &stmt.kind {
        StmtKind::Var(v) => {
            let raw = member_namespace_view(&v.attrs, package, colon_qname);
            let ns = normalize_ns_with(&raw, Some(uris), uris);
            let is_static = v.attrs.has_modifier(asc_parser::ast::Modifiers::STATIC);
            v.bindings
                .iter()
                .map(|b| MemberDetail {
                    name: b.name.to_string(),
                    namespaces: vec![ns.clone()],
                    has_get: true,
                    has_set: !v.is_const,
                    has_method: false,
                    is_static,
                    is_const: v.is_const,
                    is_final: false,
                    is_data: true,
                    param_types: Vec::new(),
                    value_type: b.ty.as_ref().map(asc_parser::ast::TypeRef::qualified),
                    init_null: v.is_const
                        && b.init.as_ref().is_some_and(|init| {
                            matches!(init.kind, asc_parser::ast::ExprKind::Null)
                        }),
                })
                .collect()
        }
        StmtKind::Function(f) => accessor_name(f).map_or_else(Vec::new, |name| {
            let raw = member_namespace_view(&f.attrs, package, colon_qname);
            vec![MemberDetail {
                name,
                namespaces: vec![normalize_ns_with(&raw, Some(uris), uris)],
                has_get: !f.is_setter,
                has_set: f.is_setter,
                has_method: !f.is_getter && !f.is_setter,
                is_static: f.attrs.has_modifier(asc_parser::ast::Modifiers::STATIC),
                is_const: false,
                is_final: f.attrs.has_modifier(asc_parser::ast::Modifiers::FINAL),
                is_data: false,
                param_types: sig_param_types(&f.sig.params),
                value_type: f
                    .sig
                    .return_type
                    .as_ref()
                    .map(asc_parser::ast::TypeRef::qualified),
                init_null: false,
            }]
        }),
        _ => Vec::new(),
    }
}
