//! Non-strict (`-strict=false`) scope-set multinames: class-scope
//! member forms and the package-scope script-init base form.

use ash_abc_core::constant_pool::{C_NAMESPACE, C_PACKAGE_INTERNAL_NS, Multiname};

impl super::super::Emitter<'_> {
    /// Bare call target: wildcard/imported/uppercase names get the
    /// package QName; other bare functions keep the public shape
    /// (non-strict resolves over the scope set via `bare_global_mn`).
    pub(in crate::emitter) fn bare_call_mn(&mut self, name: &str) -> u32 {
        if let Some(dotted) = self.wildcard_package_fn(name) {
            self.bare_global_mn(&dotted)
        } else if self.imports.explicit.contains_key(name)
            || name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        {
            self.bare_global_mn(name)
        } else if let Some(mn) = self.nostrict_ident_mn(name) {
            mn
        } else {
            self.qname_public(name)
        }
    }

    /// Bare global load: explicit import → package QName, else public.
    /// Under `-strict=false` a bare (undotted) identifier instead
    /// resolves over the enclosing scope set plus its explicit
    /// import's package (`nostrict_ident_mn`); dotted names keep
    /// the qualified shape at both strict values.
    pub(in crate::emitter) fn bare_global_mn(&mut self, name: &str) -> u32 {
        if let Some(mn) = self.nostrict_ident_mn(name) {
            return mn;
        }
        let (ns_uri, short) = self.resolve_type_name(name);
        if ns_uri.is_empty() {
            self.qname_public(&short)
        } else {
            self.pool.qname_package(&ns_uri, &short)
        }
    }

    /// Late-form (`as`/`is`) type multiname: property-lookup order
    /// (name first, like `FindProperty`), `None` for `*`/`void`/missing
    /// types. Parameterized types (`Vector.<T>`) stay on the static
    /// `TypeName` path at the call site (the reference folds those
    /// through `ApplyType`; see the emitter module docs). Under
    /// `-strict=false` the type name is an ordinary identifier and
    /// takes the scope-set multiname (dotted bases stay qualified).
    pub(in crate::emitter) fn late_type_mn(
        &mut self,
        t: &ash_asc_parser::ast::TypeRef,
    ) -> Option<u32> {
        if t.is_star() || t.is_error() || t.is_void() || !t.args().is_empty() {
            return None;
        }
        if let Some(mn) = self.nostrict_ident_mn(&t.head()) {
            return Some(mn);
        }
        let (ns_uri, short) = self.resolve_type_name(&t.head());
        Some(self.pool.qname_package(&ns_uri, &short))
    }

    /// Non-strict (`-strict=false`) member multiname: the scope-set
    /// form when strict resolution is off, else `None` (the caller
    /// keeps its resolved-`QName` shape). Under `-strict=false` the
    /// reference never promotes member references to slots
    /// (`As3Compiler.java:660-663`, `CompilerAPI.java:335-339`), so
    /// `GetProperty`/`SetProperty` resolve every name over the
    /// enclosing class's `used_namespaces` set
    /// (`CodeGenerator.java:992-1010,1189-1224`).
    pub(in crate::emitter) fn nostrict_scope_mn(&mut self, name: &str) -> Option<u32> {
        if self.strict {
            return None;
        }
        self.scope_set_mn(name, false)
    }

    /// Non-strict *identifier* multiname (`FlowAnalyzer.evaluate
    /// (IdentifierNode)`, `FlowAnalyzer.java:193-221`): the enclosing
    /// scope's `used_namespaces` (class set inside a class, package
    /// set at script/package level) plus the namespaces recorded for
    /// an explicit import of `name` (`importednames`, populated by
    /// `ImportDirectiveNode` evaluation,
    /// `FlowAnalyzer.java:5741-5770`); wildcard-import packages
    /// already join the scope sets themselves (`:5772-5780`). The
    /// codegen then emits a `Multiname` over that set
    /// (`ActionBlockEmitter.FindProperty`,
    /// `ActionBlockEmitter.java:3738-3745`: a `QName` only when
    /// qualified with exactly one namespace). Dotted names are
    /// qualified identifiers and keep their `QName` shape.
    pub(in crate::emitter) fn nostrict_ident_mn(&mut self, name: &str) -> Option<u32> {
        if self.strict || name.contains('.') {
            return None;
        }
        let mut ids = if let Some(ids) = self.scope_ns_ids() {
            ids
        } else {
            let pkg_uri = self.imports.package.clone();
            self.package_scope_ns_ids(&pkg_uri)
        };
        self.push_imported_ns(&mut ids, name);
        let set = self.pool.ns_set(&ids);
        let n = self.pool.string(name);
        Some(self.pool.multiname(Multiname::Multiname {
            name: n,
            ns_set: set,
        }))
    }

    /// Append the package namespace of an explicit import of `name`
    /// (`importednames[name]` in the reference), when not present.
    fn push_imported_ns(&mut self, ids: &mut Vec<u32>, name: &str) {
        let Some(path) = self.imports.explicit.get(name).cloned() else {
            return;
        };
        let Some((pkg, _)) = path.rsplit_once('.') else {
            return;
        };
        if pkg.is_empty() {
            return;
        }
        let id = self.pool.package_ns(pkg);
        if !ids.contains(&id) {
            ids.push(id);
        }
    }

    /// Package-definition `used_namespaces` ids: builtin, the public
    /// package pair, wildcard imports, the internal segment,
    /// file-private (`FlowAnalyzer.java:2922-2934` plus `:5774`).
    fn package_scope_ns_ids(&mut self, pkg_uri: &str) -> Vec<u32> {
        let builtin_uri = self.pool.string("http://adobe.com/AS3/2006/builtin");
        let builtin = self.pool.namespace(C_NAMESPACE, builtin_uri);
        let mut ids: Vec<u32> = vec![builtin, self.pool.package_ns("")];
        if !pkg_uri.is_empty() {
            ids.push(self.pool.package_ns(pkg_uri));
        }
        self.push_wildcard_packages(&mut ids);
        let internal_uri = self.pool.string(pkg_uri);
        ids.push(self.pool.namespace(C_PACKAGE_INTERNAL_NS, internal_uri));
        let file_priv = self.file_private_ns();
        ids.push(file_priv);
        ids
    }

    /// Package-scope multiname for `name` over the package
    /// definition's `used_namespaces` set (builtin namespace, the
    /// public package pair, wildcard imports, the internal segment,
    /// file-private): the script-init doubled base resolution under
    /// `-strict=false` re-evaluates the base name in the package
    /// definition scope (`CodeGenerator.java:4390-4393` pushes
    /// `node.pkgdef.used_namespaces` before the class evaluation).
    pub(in crate::emitter) fn package_scope_mn(&mut self, pkg_uri: &str, name: &str) -> u32 {
        let mut ids = self.package_scope_ns_ids(pkg_uri);
        // The base identifier's ref namespaces add its explicit
        // import's package (`FlowAnalyzer.java:203-214`): without it
        // the doubled resolution cannot find e.g. `Sprite`.
        self.push_imported_ns(&mut ids, name);
        let set = self.pool.ns_set(&ids);
        let n = self.pool.string(name);
        self.pool.multiname(Multiname::Multiname {
            name: n,
            ns_set: set,
        })
    }
    /// Scope-set ids with the protected entry taken from the direct
    /// superclass (the `super` variant): for an `Object` direct
    /// superclass this is the `Protected("Object")` set the strict
    /// Object-super shape already uses; under `-strict=false` every
    /// named `super` access takes this set (probe-verified).
    pub(super) fn super_scope_ns_ids(&mut self) -> Option<Vec<u32>> {
        self.scope_ns_ids_for_super_protected(true)
    }

    /// Protected-namespace entry for a scope set: the enclosing
    /// class's own, or — `super_prot` — the direct superclass's
    /// (`chain` is most-ancestral first, direct base last; an
    /// `Object` direct base yields `Protected("Object")`).
    pub(super) fn scope_prot_ns(
        &mut self,
        super_prot: bool,
        pkg_uri: &str,
        short: &str,
        chain: &[String],
    ) -> u32 {
        if !super_prot {
            return self.prot_ns_of(pkg_uri, short);
        }
        match chain.last() {
            Some(dotted) => {
                let (pkg, cls) = match dotted.rfind('.') {
                    Some(i) => (&dotted[..i], &dotted[i + 1..]),
                    None => ("", dotted.as_str()),
                };
                let pkg = pkg.to_string();
                let cls = cls.to_string();
                self.prot_ns_of(&pkg, &cls)
            }
            None => self.prot_ns_of("", "Object"),
        }
    }
}
