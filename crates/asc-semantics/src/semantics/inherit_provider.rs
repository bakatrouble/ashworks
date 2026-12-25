//! Semantics: inherited-conflict view provider: local/catalog class
//! views, `InterfaceWalker` BFS, and interface-alias synthesis for
//! the 1152 check in `inherit_conflict.rs`.

use super::core::Resolver;
use super::member_details::{FileImports, normalize_ns_with};
use crate::typed::{ClassCatalog, ClassView, MemberDetail, NamespaceView, NsKind};
use ash_asc_parser::NodeId;
use ash_asc_parser::lexer::Span;
use ash_ids::QName;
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

/// One class/interface definition as collected, for the typed
/// class facts: recorded for every definition —
/// including outside-`package` ones the package tables skip and
/// duplicate definitions the tables overwrite — in collection
/// order, with the written base(s) and member details.
#[derive(Clone, Debug)]
pub(crate) struct ClassNodeRec {
    pub(crate) file: usize,
    pub(crate) node: NodeId,
    pub(crate) span: Span,
    pub(crate) name: String,
    pub(crate) package: String,
    pub(crate) is_interface: bool,
    pub(crate) is_dynamic: bool,
    /// Written `extends` target (classes only).
    pub(crate) base: Option<ash_asc_parser::ast::TypeRef>,
    /// Written `extends` targets (interfaces only).
    pub(crate) bases: Vec<ash_asc_parser::ast::TypeRef>,
    pub(crate) member_details: Vec<MemberDetail>,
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
    pub(crate) attrs: ash_asc_parser::ast::Attrs,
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
    pub(crate) attrs: ash_asc_parser::ast::Attrs,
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

impl<'a> Provider<'a> {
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
        let mapped = normalize_ns_with(view, per_file, &self.resolver.namespace_uris);
        if mapped != *view {
            return mapped;
        }
        self.imported_namespace(view).unwrap_or(mapped)
    }

    /// Import scope (explicit and wildcard) of `file`.
    pub(crate) fn file_imports(&self, file: usize) -> &'a FileImports {
        static EMPTY: std::sync::LazyLock<FileImports> =
            std::sync::LazyLock::new(FileImports::default);
        self.resolver
            .explicit_imports_by_file
            .get(file)
            .unwrap_or(&EMPTY)
    }

    /// A user namespace whose candidate packages key no source
    /// definition: a library namespace (`import flash.utils.flash_proxy;`
    /// or a wildcard-imported package) resolves through the catalog,
    /// the first candidate package that defines it winning (ASC scope
    /// lookup).
    fn imported_namespace(&self, view: &NamespaceView) -> Option<NamespaceView> {
        if view.kind != NsKind::Custom {
            return None;
        }
        let (homes, name) = view.uri.strip_prefix("user:")?.rsplit_once(':')?;
        let catalog = self.catalog?;
        let uri = homes
            .split('|')
            .filter(|home| !home.is_empty())
            .find_map(|home| catalog.namespace_uri(&format!("{home}.{name}")))?;
        Some(NamespaceView {
            kind: NsKind::Custom,
            uri,
        })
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

/// Printed parameter types for one signature, encoding the
/// `decl_styles` the argument checks need: `...` for the rest
/// parameter (always last), a `?` prefix for optional (defaulted)
/// parameters, `*` for untyped/`*`. Shared by every
/// `MemberDetail.param_types` producer and the coercion walk's
/// own signature tables.
pub(crate) fn sig_param_types(params: &[ash_asc_parser::ast::Param]) -> Vec<String> {
    params
        .iter()
        .map(|p| {
            if p.rest {
                "...".to_string()
            } else {
                let ty =
                    p.ty.as_ref()
                        .map_or_else(|| "*".to_string(), ash_asc_parser::ast::TypeRef::qualified);
                if p.default.is_some() {
                    format!("?{ty}")
                } else {
                    ty
                }
            }
        })
        .collect()
}
