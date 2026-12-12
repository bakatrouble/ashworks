//! Namespace and type-name resolution: pool namespaces, sets, multinames, imports.

use crate::constant_pool::{
    C_NAMESPACE, C_PACKAGE_INTERNAL_NS, C_PRIVATE_NS, C_PROTECTED_NS, Multiname,
};
use asc_frontend::ast as A;
use std::collections::HashMap;
use std::collections::HashSet;

impl<'a> super::Emitter<'a> {
    /// Resolve `name` (simple or dotted) to `(ns_uri, short)`: explicit
    /// imports and dotted annotations first, then same-file classes (scope
    /// package preferred), then the implicit `__AS3__.vec` `Vector`, else
    /// the public namespace fallback.
    pub(super) fn resolve_type_name(&self, name: &str) -> (String, String) {
        if name == "Vector" {
            return ("__AS3__.vec".to_string(), "Vector".to_string());
        }
        if let Some(i) = name.rfind('.') {
            return (name[..i].to_string(), name[i + 1..].to_string());
        }
        if let Some(qname) = self.imports.explicit.get(name) {
            if let Some(i) = qname.rfind('.') {
                return (qname[..i].to_string(), qname[i + 1..].to_string());
            }
            return (String::new(), qname.clone());
        }
        if let Some(uris) = self.same_file.get(name) {
            let uri = uris
                .iter()
                .find(|u| **u == self.imports.package)
                .or_else(|| uris.first());
            if let Some(uri) = uri {
                return ((*uri).clone(), name.to_string());
            }
        }
        (String::new(), name.to_string())
    }

    /// Flatten a member chain rooted at an identifier (`a.b.C`) to its
    /// dotted name when it resolves as a class reference: an explicit
    /// import value, a same-file class, or (root not a local/member) a
    /// multi-segment name ending in an uppercase segment.
    /// Bare global load multiname: explicit-import resolution to the
    /// imported package QName, else the public fallback.
    pub(super) fn bare_global_mn(&mut self, name: &str) -> u32 {
        let (ns_uri, short) = self.resolve_type_name(name);
        if ns_uri.is_empty() {
            self.qname_public(&short)
        } else {
            self.pool.qname_name_first(&ns_uri, &short)
        }
    }

    pub(super) fn dotted_class_name(
        &self,
        fr: &super::frame::Frame,
        expr: &A::Expr,
    ) -> Option<String> {
        let mut segments = Vec::new();
        let mut cur = expr;
        loop {
            match &cur.kind {
                A::ExprKind::Member { base, selector } => {
                    let A::SelectorKind::Name(seg) = &selector.kind else {
                        return None;
                    };
                    segments.push(seg.clone());
                    cur = base;
                }
                A::ExprKind::Ident(root) => {
                    segments.push(root.clone());
                    break;
                }
                _ => return None,
            }
        }
        segments.reverse();
        let root = &segments[0];
        if fr.locals.contains_key(root) || self.own_member(root).is_some() {
            return None;
        }
        let dotted = segments.join(".");
        if self.imports.explicit.values().any(|v| v == &dotted) {
            return Some(dotted);
        }
        let (pkg, short) = dotted.rsplit_once('.')?;
        if self
            .same_file
            .get(short)
            .is_some_and(|uris| uris.iter().any(|u| u.as_str() == pkg))
        {
            return Some(dotted);
        }
        let last_upper = segments
            .last()
            .and_then(|s| s.chars().next())
            .is_some_and(|c| c.is_ascii_uppercase());
        if segments.len() >= 3 && last_upper {
            return Some(dotted);
        }
        None
    }

    /// Interface (class `implements`, interface `extends`) multiname: a base
    /// that resolves as written — dotted, an explicit import, or a
    /// same-file class — keeps its own package and is never re-prefixed
    /// with the current one. A bare name the local index cannot resolve
    /// keeps the pre-existing current-package shape.
    pub(super) fn interface_mn(&mut self, base: &str, pkg_uri: &str) -> u32 {
        let head = base.split_once(".<").map_or(base, |(h, _)| h);
        let (ns_uri, short) = self.resolve_type_name(head);
        let ns_uri = if ns_uri.is_empty() && !head.contains(['.', ':']) {
            pkg_uri.to_string()
        } else {
            ns_uri
        };
        // `makeMultiname` order: name first, then the namespace set.
        let name = self.pool.string(&short);
        let pns = self.pool.package_ns(&ns_uri);
        let set = self.pool.ns_set(&[pns]);
        self.pool
            .multiname(Multiname::Multiname { name, ns_set: set })
    }

    /// `*` → 0 (absent/Any); dotted `a.b.C` splits into package-ns + short
    /// name (explicit imports, same-file classes, and `__AS3__.vec` `Vector`
    /// resolve first); `Vector.<T>` → `TypeName` over the qualified base.
    pub(super) fn type_to_mn(&mut self, t: &A::TypeExpression) -> u32 {
        if t.is_star() || t.base.is_empty() || t.base == "void" {
            return 0;
        }
        let (ns_uri, short) = self.resolve_type_name(&t.base);
        let ns = self.pool.package_ns(&ns_uri);
        let base = {
            let n = self.pool.string(&short);
            self.pool.multiname(Multiname::QName { ns, name: n })
        };
        if t.args.is_empty() {
            return base;
        }
        let mut params = Vec::with_capacity(t.args.len());
        for a in &t.args {
            params.push(self.type_to_mn(a));
        }
        self.pool
            .multiname(Multiname::TypeName { name: base, params })
    }

    /// Late-form (`as`/`is`) type multiname: property-lookup order
    /// (name first, like `FindProperty`), `None` for `*`/`void`/missing
    /// types. Parameterized types (`Vector.<T>`) stay on the static
    /// `TypeName` path at the call site (the reference folds those
    /// through `ApplyType`; see the emitter module docs).
    pub(super) fn late_type_mn(&mut self, t: &A::TypeExpression) -> Option<u32> {
        if t.is_star() || t.base.is_empty() || t.base == "void" || !t.args.is_empty() {
            return None;
        }
        let (ns_uri, short) = self.resolve_type_name(&t.base);
        Some(self.pool.qname_name_first(&ns_uri, &short))
    }

    /// Return-type multiname: explicit `:void` is `QName(public, "void")`
    /// (the reference records it; only *missing* annotations use index 0).
    pub(super) fn return_type_to_mn(&mut self, t: Option<&A::TypeExpression>) -> u32 {
        match t {
            None => 0,
            Some(ty) if ty.base == "void" && ty.args.is_empty() => {
                let ns = self.pool.public_ns();
                let n = self.pool.string("void");
                self.pool.multiname(Multiname::QName { ns, name: n })
            }
            Some(ty) => self.type_to_mn(ty),
        }
    }

    /// Protected namespace for `pkg_uri:Class` (`Class` when unpackaged).
    /// Created at class-record time in the reference (pool order), but also
    /// on demand for body codegen; the pool dedups both to one entry.
    pub(super) fn prot_ns_of(&mut self, pkg_uri: &str, class: &str) -> u32 {
        let qual = if pkg_uri.is_empty() {
            class.to_string()
        } else {
            format!("{pkg_uri}:{class}")
        };
        let s = self.pool.string(&qual);
        self.pool.namespace(C_PROTECTED_NS, s)
    }

    /// Namespace-variable loads use `Namespace(pkg)`-kind QNames
    /// (MXML document-class compile) instead of `Package(pkg)`.
    pub fn set_ns_var_kind_namespace(&mut self, on: bool) {
        self.ns_var_kind_namespace = on;
    }

    /// Reporting name of the source file under emission. The reference
    /// file-internal namespace (in every class scope set) is named
    /// `<basename>$<ticket>` after it; `None` keeps the empty name.
    pub fn set_source_name(&mut self, name: Option<String>) {
        self.source_name = name;
    }

    /// File-internal private namespace pool index, created once: the
    /// reference names it `<basename>$30` for the first file of a
    /// compilation (`Context.getFileInternalNamespaceName`, ticket
    /// counter). The merge zeroes private names when debugging is off,
    /// so only the unoptimized ABC size observes the string.
    pub(super) fn file_private_ns(&mut self) -> u32 {
        if let Some(ns) = self.file_private_ns {
            return ns;
        }
        let name = match &self.source_name {
            Some(src) => {
                let base = src.rsplit(['/', '\\']).next().unwrap_or(src.as_str());
                format!("{base}$30")
            }
            None => String::new(),
        };
        let name_idx = self.pool.string(&name);
        let ns = self.pool.namespace(C_PRIVATE_NS, name_idx);
        self.file_private_ns = Some(ns);
        ns
    }

    /// Keep `MethodInfo` debug names and parameter names (mirrors the
    /// `-optimize=false` reference output). Off by default: the default
    /// release compile (and the blessed binary-SDK SWFs) carries neither.
    pub fn set_debug(&mut self, on: bool) {
        self.debug = on;
    }

    /// Attach an external base-chain source (see [`ClassChainSource`]).
    /// `None` (default) keeps the same-file fallback.
    pub fn set_chain_source(&mut self, chains: Option<&'a dyn super::ClassChainSource>) {
        self.chain_src = chains;
    }

    /// Drop bare `trace(...)` statement calls (default `true`, mirroring
    /// flex-config `omit-trace-statements`).
    pub fn set_omit_trace(&mut self, on: bool) {
        self.omit_trace = on;
    }

    /// Register forward-referenced classes (dotted `pkg.Class`, from
    /// [`super::namespaces::qualify_pkg`]): their script traits carry slot
    /// `0` with a self-lookup dance (see `placeholders`).
    pub fn set_placeholders<S: std::hash::BuildHasher>(&mut self, names: HashSet<String, S>) {
        self.placeholders = names.into_iter().collect();
    }

    /// Namespace for a class/interface name: `private` → the class's own
    /// private namespace, `protected` → its protected namespace, `internal`
    /// → `PackageInternal(pkg)`, anything else the enclosing package.
    /// `private_ns` is the class's own (setup when the class opens).
    pub(super) fn class_ns_of(
        &mut self,
        attrs: &[String],
        pkg_uri: &str,
        class: &str,
        private_ns: u32,
    ) -> u32 {
        let has = |n: &str| attrs.iter().any(|a| a == n);
        if has("private") {
            return private_ns;
        }
        if has("protected") || has("static_protected") {
            return self.prot_ns_of(pkg_uri, class);
        }
        if has("internal") {
            let s = self.pool.string(pkg_uri);
            return self.pool.namespace(C_PACKAGE_INTERNAL_NS, s);
        }
        if let Some(user) = self.user_ns_attr(attrs) {
            // A namespace with a known URI value (`mx_internal` from the
            // framework catalog) places members in `Namespace(uri)`.
            if let Some(uri) = self.namespace_uri_value(&user) {
                let s = self.pool.string(&uri);
                return self.pool.namespace(C_NAMESPACE, s);
            }
            let s = self.pool.string(&user);
            return self.pool.namespace(C_PACKAGE_INTERNAL_NS, s);
        }
        self.pool.package_ns(pkg_uri)
    }

    /// URI value of a user namespace by short name: same-file
    /// `namespace X = "uri"` definitions first, then the explicit import
    /// resolved through the chain source's external catalog.
    pub(super) fn namespace_uri_value(&self, short: &str) -> Option<String> {
        if let Some(uri) = self.namespace_values.get(short) {
            return Some(uri.clone());
        }
        let dotted = self.imports.explicit.get(short)?;
        let src = self.chain_src?;
        src.namespace_value(dotted)
    }

    /// The user namespace named by a member attribute, if any: a namespace
    /// registered by indexing (`index_program`), else — for single-program
    /// emission, where the defining sibling unit was never indexed — any
    /// attribute that is not a known keyword (the parser only attaches
    /// those as namespace qualifiers).
    pub(super) fn user_ns_attr(&self, attrs: &[String]) -> Option<String> {
        attrs
            .iter()
            .find(|a| self.user_namespaces.contains(a.as_str()))
            .or_else(|| attrs.iter().find(|a| !is_keyword_attr(a)))
            .cloned()
    }

    /// Debug `ns:` part for a member method: `private` members record as
    /// `{region}/private:{name}`; a user namespace member as
    /// `{region}/{ns}:{name}`; interface members as `{region}/{iface}:{name}`;
    /// everything else has none.
    pub(super) fn member_ns_part(&self, attrs: &[String], iface: Option<&str>) -> Option<String> {
        if let Some(name) = iface {
            return Some(name.to_string());
        }
        if attrs.iter().any(|a| a == "private") {
            return Some("private".to_string());
        }
        self.user_ns_attr(attrs)
    }
}

/// Whether an attribute string is a built-in keyword (never a user
/// namespace name).
fn is_keyword_attr(a: &str) -> bool {
    matches!(
        a,
        "public"
            | "private"
            | "protected"
            | "static_protected"
            | "internal"
            | "static"
            | "final"
            | "override"
            | "dynamic"
            | "native"
            | "prototype"
            | "get"
            | "set"
    )
}

/// Dotted qualified name (`pkg.Class`, or bare `Class`).
pub(super) fn qualify_pkg(pkg_uri: &str, name: &str) -> String {
    if pkg_uri.is_empty() {
        name.to_string()
    } else {
        format!("{pkg_uri}.{name}")
    }
}

/// Resolve a printed base/type to dotted form using the same-file index
/// (scope package preferred); unknown or already-dotted names pass through.
pub(super) fn dotted_qname(
    base: &str,
    pkg_uri: &str,
    same_file: &HashMap<String, Vec<String>>,
) -> String {
    let head = base.split_once(".<").map_or(base, |(h, _)| h);
    if head.contains(['.', ':']) {
        return head.replace(':', ".");
    }
    if let Some(uris) = same_file.get(head) {
        let uri = uris
            .iter()
            .find(|u| **u == pkg_uri)
            .or_else(|| uris.first());
        if let Some(uri) = uri {
            return qualify_pkg(uri, head);
        }
    }
    head.to_string()
}

/// Split an explicit import path (`a.b.C`) into (`a.b`, `C`).
pub(super) fn split_import(path: &str) -> Option<(&str, &str)> {
    path.rfind('.').map(|i| (&path[..i], &path[i + 1..]))
}

/// Explicit (non-wildcard) imports among script-level statements.
pub(super) fn explicit_imports(stmts: &[A::Stmt]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for stmt in stmts {
        if let A::Stmt::Import(import) = stmt
            && !import.path.ends_with(".*")
            && let Some((_, last)) = split_import(&import.path)
        {
            out.entry(last.to_string())
                .or_insert_with(|| import.path.clone());
        }
    }
    out
}
