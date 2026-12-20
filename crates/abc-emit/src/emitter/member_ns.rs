//! Class-member namespace resolution: visibility attributes to pool
//! namespaces (class names keep the enclosing package namespace).

use ash_abc_core::constant_pool::{C_NAMESPACE, C_PACKAGE_INTERNAL_NS};
use ash_asc_parser::ast as A;

impl super::Emitter<'_> {
    /// Namespace for a class/interface name: `private` → the class's own
    /// private namespace, `protected` → its protected namespace, `internal`
    /// → `PackageInternal(pkg)`, anything else the enclosing package.
    /// `private_ns` is the class's own (setup when the class opens).
    pub(super) fn class_ns_of(
        &mut self,
        attrs: &A::Attrs,
        pkg_uri: &str,
        class: &str,
        private_ns: u32,
    ) -> u32 {
        self.ns_of(attrs, pkg_uri, class, private_ns, false)
    }

    /// Namespace for a class *member* trait: as [`Self::class_ns_of`],
    /// except the visibility fallback follows member rules — explicit
    /// `public` → the public namespace `Package("")`, and an
    /// unannotated member (AS3's default `internal`) →
    /// `PackageInternal(pkg)`. (Class *names* keep the enclosing
    /// package namespace.)
    pub(super) fn member_ns_of(
        &mut self,
        attrs: &A::Attrs,
        pkg_uri: &str,
        class: &str,
        private_ns: u32,
    ) -> u32 {
        self.ns_of(attrs, pkg_uri, class, private_ns, true)
    }

    fn ns_of(
        &mut self,
        attrs: &A::Attrs,
        pkg_uri: &str,
        class: &str,
        private_ns: u32,
        for_member: bool,
    ) -> u32 {
        let has = |flag: A::Modifiers| attrs.has_modifier(flag);
        if has(A::Modifiers::PRIVATE) {
            return private_ns;
        }
        if has(A::Modifiers::PROTECTED) || has(A::Modifiers::STATIC_PROTECTED) {
            return self.prot_ns_of(pkg_uri, class);
        }
        if has(A::Modifiers::INTERNAL) {
            let s = self.pool.string(pkg_uri);
            return self.pool.namespace(C_PACKAGE_INTERNAL_NS, s);
        }
        if let Some(user) = self.user_ns_attr(attrs) {
            // A class-body namespace definition of the enclosing class
            // resolves to its namespace value (`Main/NS1`, …).
            if let Some((kind, uri)) = self.class_ns_def_value(pkg_uri, class, &user) {
                let s = self.pool.string(&uri);
                return self.pool.namespace(kind, s);
            }
            // A namespace with a known URI value (`mx_internal` from the
            // framework catalog) places members in `Namespace(uri)`.
            if let Some(uri) = self.namespace_uri_value(&user) {
                let s = self.pool.string(&uri);
                return self.pool.namespace(C_NAMESPACE, s);
            }
            let s = self.pool.string(&user);
            return self.pool.namespace(C_PACKAGE_INTERNAL_NS, s);
        }
        if for_member && has(A::Modifiers::PUBLIC) {
            return self.pool.public_ns();
        }
        if for_member {
            let s = self.pool.string(pkg_uri);
            return self.pool.namespace(C_PACKAGE_INTERNAL_NS, s);
        }
        self.pool.package_ns(pkg_uri)
    }

    /// `(kind, URI)` of a class-body namespace definition `short` of
    /// class `class` in package `pkg_uri`, when the class defines it.
    pub(super) fn class_ns_def_value(
        &self,
        pkg_uri: &str,
        class: &str,
        short: &str,
    ) -> Option<(u8, String)> {
        let dotted = super::namespaces::qualify_pkg(pkg_uri, class);
        self.class_ns_defs.get(&dotted)?.get(short).cloned()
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
    pub(super) fn user_ns_attr(&self, attrs: &A::Attrs) -> Option<String> {
        attrs
            .words()
            .find(|w| self.user_namespaces.contains(w.as_str()))
            .or_else(|| {
                attrs
                    .words()
                    .find(|w| A::Modifiers::from_word(w.as_str()).is_none())
            })
            .map(|w| w.as_str().to_string())
    }
}
