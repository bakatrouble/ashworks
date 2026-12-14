//! Non-strict (`-strict=false`) scope-set multinames: class-scope
//! member forms and the package-scope script-init base form.

use crate::constant_pool::{C_NAMESPACE, C_PACKAGE_INTERNAL_NS, Multiname};

impl super::super::Emitter<'_> {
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

    /// Package-scope multiname for `name` over the package
    /// definition's `used_namespaces` set (builtin namespace, the
    /// public package pair, wildcard imports, the internal segment,
    /// file-private): the script-init doubled base resolution under
    /// `-strict=false` re-evaluates the base name in the package
    /// definition scope (`CodeGenerator.java:4390-4393` pushes
    /// `node.pkgdef.used_namespaces` before the class evaluation).
    pub(in crate::emitter) fn package_scope_mn(&mut self, pkg_uri: &str, name: &str) -> u32 {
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
        self.scope_ns_ids_inner(true)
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
