//! Semantics: member trait details for class/interface members
//! (split from `inherit_provider.rs` for the line cap).

use super::inherit_provider::sig_param_types;
use super::util::accessor_name;
use crate::typed::{MemberDetail, NamespaceView, NsKind};
use ash_asc_parser::ast::{Attrs, Stmt, StmtKind};
use std::collections::HashMap;

/// A file's import scope for user-namespace words: explicit
/// `import pkg.Name;` and wildcard `import pkg.*;` packages.
#[derive(Debug, Default, Clone)]
pub(crate) struct FileImports {
    pub(crate) explicit: HashMap<String, String>,
    pub(crate) wildcards: Vec<String>,
}

impl FileImports {
    /// Home key of the namespace word `name` written in `package`:
    /// the explicit import's package, else the member's own package
    /// followed by the wildcard packages (`|`-separated candidates,
    /// first definition wins at normalization — ASC scope lookup).
    pub(crate) fn home(&self, package: &str, name: &str) -> String {
        if let Some(home) = self.explicit.get(name) {
            return home.clone();
        }
        let mut home = package.to_string();
        for wildcard in &self.wildcards {
            home.push('|');
            home.push_str(wildcard);
        }
        home
    }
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
        let uri = pkg.split('|').find_map(|candidate| {
            let key = (candidate.to_string(), name.to_string());
            primary
                .and_then(|m| m.get(&key))
                .or_else(|| fallback.get(&key))
        });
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
    attrs: &Attrs,
    package: &str,
    colon_qname: &str,
    imports: &FileImports,
) -> NamespaceView {
    if let Some(user) = super::util::first_user_namespace_word(attrs) {
        return NamespaceView {
            kind: NsKind::Custom,
            uri: format!(
                "user:{}:{}",
                imports.home(package, user.as_str()),
                user.as_str()
            ),
        };
    }
    if attrs.has_modifier(ash_asc_parser::ast::Modifiers::PRIVATE) {
        NamespaceView {
            kind: NsKind::Private,
            uri: colon_qname.to_string(),
        }
    } else if attrs.has_modifier(ash_asc_parser::ast::Modifiers::PROTECTED) {
        NamespaceView::protected(colon_qname)
    } else if attrs.has_modifier(ash_asc_parser::ast::Modifiers::PUBLIC) {
        NamespaceView::public()
    } else {
        NamespaceView::internal(package)
    }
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
    imports: &FileImports,
) -> Vec<MemberDetail> {
    match &stmt.kind {
        StmtKind::Var(v) => {
            let raw = member_namespace_view(&v.attrs, package, colon_qname, imports);
            let ns = normalize_ns_with(&raw, Some(uris), uris);
            let is_static = v.attrs.has_modifier(ash_asc_parser::ast::Modifiers::STATIC);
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
                    value_type: b.ty.as_ref().map(ash_asc_parser::ast::TypeRef::qualified),
                    init_null: v.is_const
                        && b.init.as_ref().is_some_and(|init| {
                            matches!(init.kind, ash_asc_parser::ast::ExprKind::Null)
                        }),
                    attr_words: attr_words_of(&v.attrs),
                    is_class: false,
                })
                .collect()
        }
        StmtKind::Function(f) => accessor_name(f).map_or_else(Vec::new, |name| {
            let raw = member_namespace_view(&f.attrs, package, colon_qname, imports);
            vec![MemberDetail {
                name,
                namespaces: vec![normalize_ns_with(&raw, Some(uris), uris)],
                has_get: !f.is_setter,
                has_set: f.is_setter,
                has_method: !f.is_getter && !f.is_setter,
                is_static: f.attrs.has_modifier(ash_asc_parser::ast::Modifiers::STATIC),
                is_const: false,
                is_final: f.attrs.has_modifier(ash_asc_parser::ast::Modifiers::FINAL),
                is_data: false,
                param_types: sig_param_types(&f.sig.params),
                value_type: f
                    .sig
                    .return_type
                    .as_ref()
                    .map(ash_asc_parser::ast::TypeRef::qualified),
                init_null: false,
                attr_words: attr_words_of(&f.attrs),
                is_class: false,
            }]
        }),
        // Nested class/interface members carry trait kind Class in
        // the emitter's member index (facts); the detail
        // shape otherwise stays inert for the inherit checks.
        StmtKind::Class(k) => vec![class_like_detail(
            k.name.to_string(),
            &k.attrs,
            package,
            colon_qname,
            uris,
            imports,
        )],
        StmtKind::Interface(k) => vec![class_like_detail(
            k.name.to_string(),
            &k.attrs,
            package,
            colon_qname,
            uris,
            imports,
        )],
        _ => Vec::new(),
    }
}

/// Written attribute words in source order.
fn attr_words_of(attrs: &Attrs) -> Vec<String> {
    attrs.words.iter().map(|w| w.as_str().to_string()).collect()
}

/// Trait detail of a nested class/interface member (kind Class).
fn class_like_detail(
    name: String,
    attrs: &Attrs,
    package: &str,
    colon_qname: &str,
    uris: &HashMap<(String, String), String>,
    imports: &FileImports,
) -> MemberDetail {
    MemberDetail {
        name,
        namespaces: vec![normalize_ns_with(
            &member_namespace_view(attrs, package, colon_qname, imports),
            Some(uris),
            uris,
        )],
        has_get: false,
        has_set: false,
        has_method: false,
        is_static: attrs.has_modifier(ash_asc_parser::ast::Modifiers::STATIC),
        is_const: false,
        is_final: attrs.has_modifier(ash_asc_parser::ast::Modifiers::FINAL),
        is_data: false,
        param_types: Vec::new(),
        value_type: None,
        init_null: false,
        attr_words: attr_words_of(attrs),
        is_class: true,
    }
}
