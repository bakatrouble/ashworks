//! Namespace and type-name resolution: pool namespaces, sets, multinames, imports.

use crate::constant_pool::{C_PRIVATE_NS, C_PROTECTED_NS, Multiname};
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
        // Cross-unit (same-compilation) types named through a wildcard
        // import: the driver census knows their dotted names.
        if let Some(dotted) = self.ext_type_dotted(name) {
            return split_pkg_short(&dotted);
        }
        // Compiled-library types named through a wildcard import
        // (playerglobal/framework): resolved by the chain source.
        if let Some(src) = self.chain_src
            && let Some(dotted) = pick_dotted(
                src.library_type_candidates(name),
                &self.imports.package,
                name,
            )
        {
            return split_pkg_short(&dotted);
        }
        (String::new(), name.to_string())
    }

    /// Dotted name of a same-compilation (other-unit) type by short
    /// name: the current package wins, else the unique candidate.
    fn ext_type_dotted(&self, short: &str) -> Option<String> {
        let mut cands: Vec<String> = self
            .ext_classes
            .members
            .keys()
            .chain(self.ext_classes.interfaces.iter())
            .chain(self.ext_classes.bases.keys())
            .filter(|d| d.rsplit('.').next() == Some(short))
            .cloned()
            .collect();
        cands.sort();
        cands.dedup();
        pick_dotted(cands, &self.imports.package, short)
    }

    /// `import pkg.*` package function (no type census entry, probed):
    /// the reference still resolves it to the declaring package.
    pub(super) fn wildcard_package_fn(&self, name: &str) -> Option<&'static str> {
        (name == "getDefinitionByName"
            && self
                .imports
                .wildcard_packages
                .iter()
                .any(|p| p == "flash.utils"))
        .then_some("flash.utils.getDefinitionByName")
    }

    /// Bare call target: wildcard/imported/uppercase names get the package
    /// QName; other bare functions keep the public shape.
    pub(super) fn bare_call_mn(&mut self, name: &str) -> u32 {
        if let Some(dotted) = self.wildcard_package_fn(name) {
            self.bare_global_mn(dotted)
        } else if self.imports.explicit.contains_key(name)
            || name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        {
            self.bare_global_mn(name)
        } else {
            self.qname_public(name)
        }
    }

    /// Bare global load: explicit import → package QName, else public.
    pub(super) fn bare_global_mn(&mut self, name: &str) -> u32 {
        let (ns_uri, short) = self.resolve_type_name(name);
        if ns_uri.is_empty() {
            self.qname_public(&short)
        } else {
            self.pool.qname_name_first(&ns_uri, &short)
        }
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
        let s = self.pool.string(&qual_colon(pkg_uri, class));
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
    /// reference names it `<basename>$<ticket>`
    /// (`Context.getFileInternalNamespaceName`, process-wide ticket
    /// counter). The merge zeroes private names when debugging is off,
    /// so only the unoptimized ABC size observes the string. Classes
    /// whose only ancestor is `Object` materialize the namespace before
    /// any superclass chain loads consume tickets (`$1`, verified on
    /// single-file probes); anything deeper keeps the `$30` size class
    /// (exact per-compilation tickets need driver-side simulation).
    pub(super) fn file_private_ns(&mut self) -> u32 {
        if let Some(ns) = self.file_private_ns {
            return ns;
        }
        let object_only =
            matches!(&self.cur_class, Some(cur) if cur.chain.as_slice() == ["Object"]);
        // Generated-unit kinds seed structurally (per-unit constants in
        // the reference, verified independent of program shape): the
        // FlexInit and Styles generated sources take `$0`, the
        // SystemManager loader wrapper `$1`, the FlexModuleFactory
        // generated subclass `$2`. User files keep the chain rule below.
        let kind_ticket = |base: &str| -> Option<u32> {
            if base.ends_with("_FlexInit-generated.as") || base.ends_with("_Styles.as") {
                Some(0)
            } else if base.contains("_mx_managers_SystemManager") {
                Some(1)
            } else if base.contains("_mx_core_FlexModuleFactory") {
                Some(2)
            } else {
                None
            }
        };
        let name = match &self.source_name {
            Some(src) => {
                let base = src.rsplit(['/', '\\']).next().unwrap_or(src.as_str());
                let ticket = kind_ticket(base).unwrap_or(if object_only { 1 } else { 30 });
                format!("{base}${ticket}")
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

    /// Mark this emission as the first interface-defining unit that
    /// gained an inheritance/signature dependency edge from an
    /// earlier-generated unit (driver marking, plumbed through
    /// `EmitOptions`). The script-init interface dance reads it via
    /// [`Self::interface_first_dep`].
    pub fn set_interface_first_dep(&mut self, on: bool) {
        self.interface_first_dep = on;
    }

    /// Whether this unit carries the first-dependency interface mark
    /// (see [`Self::set_interface_first_dep`]).
    #[must_use]
    pub fn interface_first_dep(&self) -> bool {
        self.interface_first_dep
    }

    /// Set the implements-entry ordinal of the unit being emitted (`0` =
    /// first/only entry, `1+` = second/subsequent). Plumbed by the driver from
    /// `implements_entry_ordinal`; consumed by `emit_script_interface`.
    pub fn set_implements_entry_ordinal(&mut self, ordinal: usize) {
        self.implements_entry_ordinal = ordinal;
    }

    /// The implements-entry ordinal for this unit (see
    /// [`Self::set_implements_entry_ordinal`]).
    #[must_use]
    pub fn implements_entry_ordinal(&self) -> usize {
        self.implements_entry_ordinal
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

/// Split a dotted type name into `(package_uri, short)`.
fn split_pkg_short(dotted: &str) -> (String, String) {
    match dotted.rfind('.') {
        Some(i) => (dotted[..i].to_string(), dotted[i + 1..].to_string()),
        None => (String::new(), dotted.to_string()),
    }
}

/// Pick the candidate in package `pkg` named `short`, else the unique
/// candidate (`None` when ambiguous).
pub(super) fn pick_dotted(cands: Vec<String>, pkg: &str, short: &str) -> Option<String> {
    if let Some(c) = cands
        .iter()
        .find(|c| split_pkg_short(c) == (pkg.to_string(), short.to_string()))
    {
        return Some(c.clone());
    }
    if cands.len() == 1 {
        return cands.into_iter().next();
    }
    None
}

/// Colon qualified name (`pkg:Class`, or bare `Class`): the form the
/// reference uses for class private/protected namespace URIs.
pub(super) fn qual_colon(pkg_uri: &str, name: &str) -> String {
    if pkg_uri.is_empty() {
        name.to_string()
    } else {
        format!("{pkg_uri}:{name}")
    }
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

/// Wildcard-import packages (`import pkg.*`) among script-level
/// statements, in source order.
pub(super) fn wildcard_imports(stmts: &[A::Stmt]) -> Vec<String> {
    let mut out = Vec::new();
    for stmt in stmts {
        if let A::Stmt::Import(import) = stmt
            && let Some(pkg) = import.path.strip_suffix(".*")
            && !out.iter().any(|p| p == pkg)
        {
            out.push(pkg.to_string());
        }
    }
    out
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
