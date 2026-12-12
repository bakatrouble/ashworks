//! Function-receiver resolution for `apply`/`call` and bare `Vector`
//! lookup multinames over the scope namespace set.

use super::frame::Frame;
use super::{MemberDecl, TRAIT_GETTER, TRAIT_METHOD};
use crate::constant_pool::{C_NAMESPACE, Multiname};
use asc_frontend::ast as A;

impl super::Emitter<'_> {
    /// Scope-set multiname for a bare `Vector` lookup: the scope set
    /// with `Package("__AS3__.vec")` appended last (the reference's
    /// `Vector` value lookup order, verified against `-optimize=false`
    /// dumps; the merge optimizer canonicalizes sets afterwards).
    pub(super) fn vector_scope_mn(&mut self) -> Option<u32> {
        let mut ids = self.scope_ns_ids()?;
        let vec_ns = self.pool.package_ns("__AS3__.vec");
        if !ids.contains(&vec_ns) {
            ids.push(vec_ns);
        }
        let set = self.pool.ns_set(&ids);
        let n = self.pool.string("Vector");
        Some(self.pool.multiname(Multiname::Multiname {
            name: n,
            ns_set: set,
        }))
    }

    /// Builtin-namespace QName (`apply`/`call` on Function values).
    pub(super) fn builtin_qname(&mut self, name: &str) -> u32 {
        let n = self.pool.string(name);
        let uri = self.pool.string("http://adobe.com/AS3/2006/builtin");
        let ns = self.pool.namespace(C_NAMESPACE, uri);
        self.pool.multiname(Multiname::QName { ns, name: n })
    }

    /// Whether `base` has static type `Function` for `apply`/`call`
    /// resolution: a Function-typed local, a method reached via
    /// `this`/`super`/implicit-this or via a class name (static
    /// method), a Function-typed own field, a function literal, or a
    /// `Function` coercion.
    pub(super) fn receiver_is_function(&self, fr: &Frame, base: &A::Expr) -> bool {
        fn member_is_fn(m: &MemberDecl) -> bool {
            m.kind == TRAIT_METHOD
                || m.kind == TRAIT_GETTER
                || m.ty
                    .as_ref()
                    .is_some_and(|t| t.base == "Function" && t.args.is_empty())
        }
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
                if fr.locals.contains_key(id) || fr.act_slot_map.contains_key(id) {
                    return false;
                }
                match self
                    .own_member(id)
                    .or_else(|| self.chain_member(id).map(|(_, m)| m))
                {
                    Some(m) => member_is_fn(&m),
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
                        Some(m) => member_is_fn(&m),
                        None => false,
                    },
                    A::ExprKind::Ident(id) => {
                        !fr.locals.contains_key(id)
                            && !fr.act_slot_map.contains_key(id)
                            && self.own_member(id).is_none()
                            && !self.resolve_type_name(id).0.is_empty()
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }
}
