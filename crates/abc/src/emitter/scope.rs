//! Scope namespace resolution: the in-class scope set for
//! computed/unresolved member access, late-name sets, and
//! Function-receiver inference for `apply`/`call`.

use super::namespaces::qualify_pkg;
use crate::constant_pool::{C_NAMESPACE, C_PACKAGE_INTERNAL_NS, C_STATIC_PROTECTED_NS, Multiname};
use asc_frontend::ast as A;

impl super::Emitter<'_> {
    /// Scope namespace set for computed/unresolved member access inside a
    /// class method (ASC `used_namespaces`): builtin, the always-open
    /// public namespace, the current package's public/internal pair, the
    /// enclosing class's private/protected namespaces, then every
    /// ancestor's static-protected namespace (alphabetical by
    /// `pkg:Class`, `Object` excluded). `None` outside a class.
    pub(super) fn scope_ns_set(&mut self) -> Option<u32> {
        self.scope_ns_set_inner(false)
    }

    /// Scope set for a bare `Vector` lookup: the scope set with
    /// `Package("__AS3__.vec")` inserted after the always-open public
    /// namespace (the reference's `Vector` value lookup carries it).
    pub(super) fn vector_scope_mn(&mut self) -> Option<u32> {
        let set = self.scope_ns_set_inner(true)?;
        let n = self.pool.string("Vector");
        Some(self.pool.multiname(Multiname::Multiname {
            name: n,
            ns_set: set,
        }))
    }

    /// Namespace set for a late (computed) name in the current scope:
    /// the class scope set inside a class, the public-only set at
    /// script level.
    pub(super) fn late_ns_set(&mut self) -> u32 {
        if let Some(set) = self.scope_ns_set() {
            set
        } else {
            let pns = self.pool.public_ns();
            self.pool.ns_set(&[pns])
        }
    }

    /// Whether `base` has static type `Function` for `apply`/`call`
    /// resolution: a Function-typed local, a method reached via
    /// `this`/`super`/implicit-this or via a class name (static
    /// method), a Function-typed own field, a function literal, or a
    /// `Function` coercion.
    pub(super) fn receiver_is_function(&self, fr: &super::frame::Frame, base: &A::Expr) -> bool {
        match &base.kind {
            A::ExprKind::Function(_) => true,
            A::ExprKind::Coerce { target, .. } => target == "Function",
            A::ExprKind::Ident(id) => {
                if fr
                    .local_types
                    .get(id)
                    .is_some_and(|t| t.base == "Function" && t.args.is_empty())
                {
                    return true;
                }
                if fr.locals.contains_key(id) {
                    return false;
                }
                match self
                    .own_member(id)
                    .or_else(|| self.chain_member(id).map(|(_, m)| m))
                {
                    Some(m) => {
                        m.kind == super::TRAIT_METHOD
                            || m.kind == super::TRAIT_GETTER
                            || m.ty
                                .as_ref()
                                .is_some_and(|t| t.base == "Function" && t.args.is_empty())
                    }
                    None => false,
                }
            }
            A::ExprKind::Member {
                base: inner,
                selector,
            } => {
                let A::SelectorKind::Name(name) = &selector.kind else {
                    return false;
                };
                match &inner.kind {
                    A::ExprKind::Super => true,
                    A::ExprKind::This => match self
                        .own_member(name)
                        .or_else(|| self.chain_member(name).map(|(_, m)| m))
                    {
                        Some(m) => {
                            m.kind == super::TRAIT_METHOD
                                || m.kind == super::TRAIT_GETTER
                                || m.ty
                                    .as_ref()
                                    .is_some_and(|t| t.base == "Function" && t.args.is_empty())
                        }
                        None => false,
                    },
                    A::ExprKind::Ident(id) => {
                        // `ClassName.method`: a class reference (not a
                        // local/member value) reaching a static method.
                        !fr.locals.contains_key(id)
                            && self.own_member(id).is_none()
                            && !self.resolve_type_name(id).0.is_empty()
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    fn scope_ns_set_inner(&mut self, include_vec: bool) -> Option<u32> {
        let cur = self.cur_class.as_ref()?;
        let pkg_uri = cur.pkg_uri.clone();
        let short = cur.short.clone();
        let private_ns = cur.private_ns;
        let chain = cur.chain.clone();
        let builtin_uri = self.pool.string("http://adobe.com/AS3/2006/builtin");
        let builtin = self.pool.namespace(C_NAMESPACE, builtin_uri);
        let mut set = vec![builtin];
        set.push(self.pool.package_ns(""));
        if include_vec {
            set.push(self.pool.package_ns("__AS3__.vec"));
        }
        if !pkg_uri.is_empty() {
            set.push(self.pool.package_ns(&pkg_uri));
        }
        let internal_name = self.pool.string(&pkg_uri);
        set.push(self.pool.namespace(C_PACKAGE_INTERNAL_NS, internal_name));
        set.push(private_ns);
        let prot = self.prot_ns_of(&pkg_uri, &short);
        set.push(prot);
        let mut uris: Vec<String> = Vec::new();
        let self_uri = if pkg_uri.is_empty() {
            short.clone()
        } else {
            format!("{pkg_uri}:{short}")
        };
        uris.push(self_uri);
        for ancestor in &chain {
            if ancestor == "Object" {
                continue;
            }
            // Dotted `pkg.Class` -> `pkg:Class` (last dot only).
            let uri = match ancestor.rfind('.') {
                Some(i) => format!("{}:{}", &ancestor[..i], &ancestor[i + 1..]),
                None => ancestor.clone(),
            };
            uris.push(uri);
        }
        uris.sort();
        uris.dedup();
        for uri in uris {
            let s = self.pool.string(&uri);
            set.push(self.pool.namespace(C_STATIC_PROTECTED_NS, s));
        }
        Some(self.pool.ns_set(&set))
    }

    /// Scope-set multiname for an unresolved member read on an
    /// `Object`-typed local (`loaderInfo.content`), or on a local typed
    /// by a same-file class whose whole ancestry is same-file and
    /// lacks the member (`d.extra = 1` on a dynamic class): ASC falls
    /// back to a dynamic lookup over the scope namespaces. `None`
    /// when the member resolves or the receiver is not such a local.
    pub(super) fn unresolved_member_mn(
        &mut self,
        fr: &super::frame::Frame,
        base: &A::Expr,
        name: &str,
    ) -> Option<u32> {
        self.cur_class.as_ref()?;
        let A::ExprKind::Ident(id) = &base.kind else {
            return None;
        };
        let object_typed = fr
            .local_types
            .get(id)
            .is_some_and(|t| t.base == "Object" && t.args.is_empty());
        if object_typed {
            if self.own_member(name).is_some() || self.chain_member(name).is_some() {
                return None;
            }
        } else if !self.same_file_typed_member_missing(fr, id, name) {
            return None;
        }
        let set = self.scope_ns_set()?;
        let n = self.pool.string(name);
        Some(self.pool.multiname(Multiname::Multiname {
            name: n,
            ns_set: set,
        }))
    }

    /// Whether local `id` is typed by a same-file class/interface
    /// (entire ancestry same-file) that does not declare `name`.
    fn same_file_typed_member_missing(
        &self,
        fr: &super::frame::Frame,
        id: &str,
        name: &str,
    ) -> bool {
        let Some(ty) = fr.local_types.get(id) else {
            return false;
        };
        let (ns, short) = self.resolve_type_name(&ty.base);
        let dotted = qualify_pkg(&ns, &short);
        if !self.same_file_members.contains_key(&dotted) {
            return false;
        }
        let chain = self.class_chain(&ns, &short);
        if chain
            .iter()
            .any(|a| a != "Object" && !self.same_file_members.contains_key(a))
        {
            return false;
        }
        !chain.iter().any(|a| {
            self.same_file_members
                .get(a)
                .is_some_and(|members| members.iter().any(|m| m.name == name))
        })
    }
}
