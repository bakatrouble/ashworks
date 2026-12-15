//! Semantics: inherited-conflict view provider: local/catalog class
//! views, `InterfaceWalker` BFS, and interface-alias synthesis for
//! the 1152 check in `inherit_conflict.rs`.

use super::core::Resolver;
use super::util::{accessor_name, is_keyword_attr};
use crate::ast::Stmt;
use crate::lexer::Span;
use crate::typed::{ClassCatalog, ClassView, MemberDetail, NamespaceView, NsKind};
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
    pub(crate) own_members: Vec<(u32, MemberDetail)>,
}

/// One class-level `var`/`const` binding.
#[derive(Clone, Debug)]
pub(crate) struct ClassVarBinding {
    pub(crate) name: String,
    pub(crate) span: Span,
    pub(crate) attrs: Vec<String>,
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
    match dotted.rsplit_once('.') {
        Some((pkg, simple)) if !pkg.is_empty() => format!("{pkg}:{simple}"),
        _ => dotted.to_string(),
    }
}

pub(crate) fn package_of(dotted: &str) -> String {
    dotted
        .rsplit_once('.')
        .map_or_else(String::new, |(pkg, _)| pkg.to_string())
}

pub(crate) fn simple_of(dotted: &str) -> &str {
    dotted.rsplit(['.', ':']).next().unwrap_or(dotted)
}

pub(crate) fn trait_matches(
    detail: &MemberDetail,
    ns: &NamespaceView,
    kind: AccessKind,
    declaring: &str,
) -> bool {
    if !detail.namespaces.contains(ns) {
        return false;
    }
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
}

/// Member namespace for a source-defined class member (`FlowAnalyzer`
/// attribute evaluation, `FlowAnalyzer.java:3208-3247`): a user-namespace
/// qualifier keys by its defining package + name (identity within one
/// compilation), `private`/`protected` by the declaring class, explicit
/// `internal` and the no-attribute default by the package-internal
/// namespace, and `public` by the empty public namespace.
pub(crate) fn member_namespace_view(
    attrs: &[String],
    package: &str,
    colon_qname: &str,
) -> NamespaceView {
    if let Some(user) = attrs.iter().find(|a| !is_keyword_attr(a)) {
        return NamespaceView {
            kind: NsKind::Custom,
            uri: format!("user:{package}:{user}"),
        };
    }
    if attrs.iter().any(|a| a == "private") {
        NamespaceView {
            kind: NsKind::Private,
            uri: colon_qname.to_string(),
        }
    } else if attrs.iter().any(|a| a == "protected") {
        NamespaceView::protected(colon_qname)
    } else if attrs.iter().any(|a| a == "public") {
        NamespaceView::public()
    } else {
        NamespaceView::internal(package)
    }
}

/// Trait detail for one class member statement.
pub(crate) fn member_details_of(
    stmt: &Stmt,
    package: &str,
    colon_qname: &str,
) -> Vec<MemberDetail> {
    match stmt {
        Stmt::Var(v) => {
            let ns = member_namespace_view(&v.attrs, package, colon_qname);
            let is_static = v.attrs.iter().any(|a| a == "static");
            v.bindings
                .iter()
                .map(|b| MemberDetail {
                    name: b.name.clone(),
                    namespaces: vec![ns.clone()],
                    has_get: true,
                    has_set: !v.is_const,
                    has_method: false,
                    is_static,
                })
                .collect()
        }
        Stmt::Function(f) => accessor_name(f).map_or_else(Vec::new, |name| {
            vec![MemberDetail {
                name,
                namespaces: vec![member_namespace_view(&f.attrs, package, colon_qname)],
                has_get: !f.is_setter,
                has_set: f.is_setter,
                has_method: !f.is_getter && !f.is_setter,
                is_static: f.attrs.iter().any(|a| a == "static"),
            }]
        }),
        _ => Vec::new(),
    }
}
