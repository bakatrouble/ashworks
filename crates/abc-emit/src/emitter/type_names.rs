//! Type-reference multinames: interface lists, declared types and
//! superclass records, resolved through
//! [`super::namespaces`] (`resolve_type_name_opt`).

use ash_abc_core::constant_pool::Multiname;
use ash_asc_parser::ast as A;

impl super::Emitter<'_> {
    /// Interface (class `implements`, interface `extends`) multiname: a base
    /// that resolves as written — dotted, an explicit import, or a
    /// same-file class — keeps its own package and is never re-prefixed
    /// with the current one. A bare name no index resolves (found in no
    /// package, hence not a found top-level either) takes the current
    /// package, matching same-package name resolution for a unit the
    /// driver generated before its dependency pulls landed; a found
    /// top-level interface stays in the public namespace.
    pub(super) fn interface_mn(&mut self, ty: &A::TypeRef, pkg_uri: &str) -> u32 {
        let head = ty.head();
        let fallback_pkg = if pkg_uri.is_empty() {
            self.imports.package.clone()
        } else {
            pkg_uri.to_string()
        };
        let (ns_uri, short) = match self.resolve_type_name_opt(&head) {
            Some(pair) => pair,
            None if !fallback_pkg.is_empty() && !head.contains(['.', ':']) => {
                (fallback_pkg, head.clone())
            }
            None => (String::new(), head.clone()),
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
    pub(super) fn type_to_mn(&mut self, t: &A::TypeRef) -> u32 {
        self.type_to_mn_with_pkg(t, None)
    }

    /// Superclass multiname: like [`Self::type_to_mn`], except a bare
    /// base name no index resolves takes the enclosing package (the
    /// `pkg_uri` of a top-level class, else the script package) instead
    /// of the public namespace. AS3 resolves a bare name inside a
    /// package same-package-first, and the reference joint compile sees
    /// every file's declarations at generate time; a root unit the
    /// driver generates before its PreLink pulls land has no census row
    /// for a same-package base yet, and a public-namespace superclass
    /// reference then fails verification (`Class X could not be
    /// found`) even though the class is defined in the same ABC. A base
    /// a census row does resolve — including a found top-level class —
    /// keeps its resolved namespace. The package guess is withheld
    /// when the name is a language top-level class (public namespace
    /// by definition) or the unit wildcards imports (the name may be
    /// a wildcard-imported library type no chain source resolved);
    /// both keep the public fallback `type_to_mn` would record.
    pub(super) fn super_to_mn(&mut self, t: &A::TypeRef, pkg_uri: &str) -> u32 {
        let fallback_pkg = if pkg_uri.is_empty() {
            self.imports.package.clone()
        } else {
            pkg_uri.to_string()
        };
        self.type_to_mn_with_pkg(t, Some(&fallback_pkg))
    }

    fn type_to_mn_with_pkg(&mut self, t: &A::TypeRef, pkg_fallback: Option<&str>) -> u32 {
        if t.is_star() || t.is_error() || t.is_void() {
            return 0;
        }
        let head = t.head();
        let (ns_uri, short) = match self.resolve_type_name_opt(&head) {
            Some(pair) => pair,
            None => match pkg_fallback {
                Some(pkg)
                    if !pkg.is_empty()
                        && !head.contains(['.', ':'])
                        && self.imports.wildcard_packages.is_empty()
                        && !is_language_top_level(&head) =>
                {
                    (pkg.to_string(), head.clone())
                }
                _ => (String::new(), head.clone()),
            },
        };
        let ns = self.pool.package_ns(&ns_uri);
        let base = {
            let n = self.pool.string(&short);
            self.pool.multiname(Multiname::QName { ns, name: n })
        };
        if t.args().is_empty() {
            return base;
        }
        let mut params = Vec::with_capacity(t.args().len());
        for a in t.args() {
            params.push(self.type_to_mn_with_pkg(a, pkg_fallback));
        }
        self.pool
            .multiname(Multiname::TypeName { name: base, params })
    }

    /// Return-type multiname: explicit `:void` is `QName(public, "void")`
    /// (the reference records it; only *missing* annotations use index 0).
    pub(super) fn return_type_to_mn(&mut self, t: Option<&A::TypeRef>) -> u32 {
        match t {
            None => 0,
            Some(ty) if ty.is_void() => {
                let ns = self.pool.public_ns();
                let n = self.pool.string("void");
                self.pool.multiname(Multiname::QName { ns, name: n })
            }
            Some(ty) => self.type_to_mn(ty),
        }
    }
}

/// AS3 language top-level classes (the public-namespace definitions
/// every program sees without a package or import, as inventoried in
/// `playerglobal.swc`). A bare reference to one of these names is a
/// public-namespace reference by definition, never a same-package one.
fn is_language_top_level(name: &str) -> bool {
    matches!(
        name,
        "ArgumentError"
            | "Array"
            | "Boolean"
            | "Class"
            | "Date"
            | "DefinitionError"
            | "Error"
            | "EvalError"
            | "Function"
            | "JSON"
            | "Math"
            | "Namespace"
            | "Number"
            | "Object"
            | "QName"
            | "RangeError"
            | "ReferenceError"
            | "RegExp"
            | "SecurityError"
            | "String"
            | "SyntaxError"
            | "TypeError"
            | "URIError"
            | "UninitializedError"
            | "VerifyError"
            | "XML"
            | "XMLList"
            | "int"
            | "uint"
    )
}
