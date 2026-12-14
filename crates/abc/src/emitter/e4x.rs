//! Member access, qualified names, descendants and other E4X shapes.

use super::frame::Frame;
use super::{Result, err};
use crate::constant_pool::Multiname;
use crate::op::{
    OP_APPLYTYPE, OP_COERCE, OP_FINDPROPSTRICT, OP_GETDESCENDANTS, OP_GETLEX, OP_GETPROPERTY,
    OP_GETSUPER, OP_POP,
};
use asc_frontend::ast as A;

impl super::Emitter<'_> {
    /// Property multiname for `.name` / `.@name` selectors.
    /// Property-lookup order (name first, like `FindProperty`).
    pub(super) fn prop_mn(&mut self, name: &str, is_attr: bool) -> u32 {
        let n = self.pool.string(name);
        let ns = self.pool.public_ns();
        self.pool.multiname(if is_attr {
            Multiname::QNameA { ns, name: n }
        } else {
            Multiname::QName { ns, name: n }
        })
    }

    pub(super) fn gen_member_load(
        &mut self,
        fr: &mut Frame,
        base: &A::Expr,
        sel: &A::Selector,
    ) -> Result<()> {
        if matches!(base.kind, A::ExprKind::Super) {
            // `super.foo`: receiver is `this`, lookup goes to the base class.
            fr.getlocal(0);
            let mn = self.super_selector_mn(fr, sel)?;
            fr.op1(OP_GETSUPER, mn, 0);
            return Ok(());
        }
        match &sel.kind {
            A::SelectorKind::Name(n) => {
                if matches!(base.kind, A::ExprKind::This) {
                    // `this.x`: member multinames (own, else inherited, else
                    // public fallback) read straight off `this`. Inside a
                    // nested closure the reference types `this` untyped:
                    // every load takes the scope-set form instead.
                    let mn = if self.fn_depth > 0 {
                        self.scope_set_mn(n, false)
                            .unwrap_or_else(|| self.prop_mn(n, false))
                    } else if let Some(mn) = self.nostrict_scope_mn(n) {
                        mn
                    } else {
                        match self.own_member(n) {
                            Some(m) => self.own_mn(&m),
                            None => match self.chain_member(n) {
                                Some((dotted, m)) => self.inherited_mn(&dotted, &m),
                                None => self.prop_mn(n, false),
                            },
                        }
                    };
                    fr.getlocal(0);
                    fr.op1(OP_GETPROPERTY, mn, 0);
                } else {
                    self.gen_value(fr, base)?;
                    let mn = if n == "*" {
                        self.any_name_scope_mn()
                    } else if let Some(mn) = self.nostrict_scope_mn(n) {
                        // Non-strict: other-receiver loads stay
                        // unresolved over the enclosing class scope set.
                        mn
                    } else {
                        self.own_class_private_mn(fr, base, n)
                            .or_else(|| self.interface_member_mn(fr, base, n))
                            .or_else(|| self.builtin_method_mn(fr, base, n))
                            .or_else(|| self.dynamic_prop_mn(fr, base, n))
                            .unwrap_or_else(|| self.prop_mn(n, false))
                    };
                    fr.op1(OP_GETPROPERTY, mn, 0);
                }
            }
            A::SelectorKind::Computed(k) => {
                self.gen_value(fr, base)?;
                self.gen_value(fr, k)?;
                let mn = self.late_scope_mn();
                fr.op1(OP_GETPROPERTY, mn, -1);
            }
            A::SelectorKind::Qualified(q) => {
                self.gen_qualified_member(fr, base, q)?;
            }
            A::SelectorKind::Descendants(inner) => {
                self.gen_value(fr, base)?;
                let mn = match &**inner {
                    A::SelectorKind::Name(n) if n == "*" => self.any_name_scope_mn(),
                    A::SelectorKind::Name(n) => self
                        .nostrict_scope_mn(n)
                        .or_else(|| self.dynamic_prop_mn(fr, base, n))
                        .unwrap_or_else(|| self.prop_mn(n, false)),
                    _ => self.descendant_mn(fr, inner)?,
                };
                fr.op1(OP_GETDESCENDANTS, mn, 0);
            }
            A::SelectorKind::Filter(conds) => {
                self.gen_filter(fr, base, conds, true)?;
            }
            A::SelectorKind::ApplyType(types) => {
                if matches!(&base.kind, A::ExprKind::Ident(n) if n == "Vector")
                    && !fr.locals.contains_key("Vector")
                    && !fr.act_slot_map.contains_key("Vector")
                {
                    let mn = self.vector_callee_mn();
                    Self::emit_getlex(fr, mn);
                } else {
                    self.gen_value(fr, base)?;
                }
                for t in types {
                    let mn = self.type_to_mn(t);
                    self.gen_multiname_value(fr, mn)?;
                }
                let n = types.len() as u32;
                fr.op1(OP_APPLYTYPE, n, -(n as i32));
            }
        }
        Ok(())
    }

    pub(super) fn selector_mn(&mut self, fr: &Frame, sel: &A::Selector) -> Result<u32> {
        match &sel.kind {
            A::SelectorKind::Name(n) => Ok(self.prop_mn(n, false)),
            A::SelectorKind::Computed(_) => {
                let pns = self.pool.public_ns();
                let set = self.pool.ns_set(&[pns]);
                Ok(self.pool.multiname(Multiname::MultinameL { ns_set: set }))
            }
            A::SelectorKind::Qualified(q) => Ok(self.qualified_mn(fr, q)),
            A::SelectorKind::Descendants(inner) => self.descendant_mn(fr, inner),
            A::SelectorKind::Filter(_) => Ok(self.prop_mn("*", false)),
            A::SelectorKind::ApplyType(_) => Err(err("applytype is not a property")),
        }
    }

    pub(super) fn qualified_mn(&mut self, fr: &Frame, q: &A::Qualified) -> u32 {
        if let Some(mn) = self.literal_ns_qname(q) {
            return mn;
        }
        let name_idx = match &q.name {
            Some(n) => self.pool.string(n),
            None => self.pool.string("*"),
        };
        // `NS::name` with a class-body namespace definition: QName in
        // the definition's namespace (any receiver; no RTQName).
        let ns = self
            .class_def_ns_idx(fr, q)
            .unwrap_or_else(|| self.pool.public_ns());
        self.pool.multiname(if q.computed.is_some() {
            if q.is_attr {
                Multiname::RTQNameLA
            } else {
                Multiname::RTQNameL
            }
        } else if q.is_attr {
            Multiname::QNameA { ns, name: name_idx }
        } else {
            Multiname::QName { ns, name: name_idx }
        })
    }

    pub(super) fn descendant_mn(&mut self, fr: &Frame, inner: &A::SelectorKind) -> Result<u32> {
        match inner {
            A::SelectorKind::Name(n) if n == "*" => Ok(self.any_name_scope_mn()),
            A::SelectorKind::Name(n) => Ok(self.prop_mn(n, false)),
            A::SelectorKind::Qualified(q) => Ok(self.qualified_mn(fr, q)),
            A::SelectorKind::Computed(_) => {
                let pns = self.pool.public_ns();
                let set = self.pool.ns_set(&[pns]);
                Ok(self.pool.multiname(Multiname::MultinameL { ns_set: set }))
            }
            A::SelectorKind::Descendants(next) => self.descendant_mn(fr, next),
            _ => Ok(self.prop_mn("*", false)),
        }
    }

    /// The qualifying namespace short name of `ns::name` when `ns` is a
    /// known namespace (explicit import, same-file definition) not
    /// shadowed by a local/captured binding; `None` otherwise (the
    /// public-name fallbacks keep their shapes).
    pub(super) fn bare_ns_qualifier(&self, fr: &Frame, q: &A::Qualified) -> Option<String> {
        if q.computed.is_some() || q.name.is_none() {
            return None;
        }
        let x = q.qualifier.as_ref()?;
        let A::ExprKind::Ident(name) = &x.kind else {
            return None;
        };
        if fr.locals.contains_key(name)
            || fr.act_slot_map.contains_key(name)
            || self.captured_var(name).is_some()
        {
            return None;
        }
        if self.imports.explicit.contains_key(name)
            || self.namespace_values.contains_key(name)
            || self.user_namespaces.contains(name)
        {
            Some(name.clone())
        } else {
            None
        }
    }

    /// Multiname for loading a namespace variable by short name
    /// (explicit-import resolution, else the current package).
    fn ns_qualifier_mn(&mut self, name: &str) -> u32 {
        if let Some(dotted) = self.imports.explicit.get(name).cloned() {
            let (pkg, short) = self.resolve_type_name(&dotted);
            if pkg.is_empty() {
                self.qname_public(&short)
            } else if self.ns_var_kind_namespace {
                let n = self.pool.string(&short);
                let s = self.pool.string(&pkg);
                let ns = self.pool.namespace(crate::constant_pool::C_NAMESPACE, s);
                self.pool.multiname(Multiname::QName { ns, name: n })
            } else {
                self.pool.qname_name_first(&pkg, &short)
            }
        } else {
            let pkg = self.imports.package.clone();
            if pkg.is_empty() {
                self.qname_public(name)
            } else {
                self.pool.qname_name_first(&pkg, name)
            }
        }
    }

    /// Push a namespace value for an `ns::name` access: `getlex <ns>`
    /// coerced to `Namespace` (the reference qualified-access prefix).
    /// In `[Mixin]` classes, script-init, and for imported (foreign)
    /// namespaces the namespace load unfolds to the
    /// `findpropstrict`+`getproperty` pair (reference LONG form for
    /// runtime-namespace accesses); locally defined namespaces keep
    /// the single `getlex`.
    pub(super) fn emit_ns_value(&mut self, fr: &mut Frame, name: &str) {
        let mn = self.ns_qualifier_mn(name);
        let long_form = self.cur_class.as_ref().is_none_or(|c| c.is_mixin)
            || self.imports.explicit.contains_key(name);
        if long_form {
            fr.op1(OP_FINDPROPSTRICT, mn, 1);
            fr.op1(OP_GETPROPERTY, mn, 0);
        } else {
            fr.op1(OP_GETLEX, mn, 1);
        }
        let ns_ty = self.qname_public("Namespace");
        fr.op1(OP_COERCE, ns_ty, 0);
    }

    /// `RTQName`/`RTQNameA` multiname for a plain `ns::name` access.
    pub(super) fn rtq_name_mn(&mut self, q: &A::Qualified) -> u32 {
        let n = self.pool.string(q.name.as_deref().unwrap_or("*"));
        self.pool.multiname(if q.is_attr {
            Multiname::RTQNameA { name: n }
        } else {
            Multiname::RTQName { name: n }
        })
    }

    pub(super) fn gen_qualified_member(
        &mut self,
        fr: &mut Frame,
        base: &A::Expr,
        q: &A::Qualified,
    ) -> Result<()> {
        let qualifier = match &q.qualifier {
            Some(x) if !matches!(x.kind, A::ExprKind::Ident(_)) => Some(x),
            _ => None,
        };
        if let Some(x) = qualifier {
            // `(e)::name` / `(e)::[k]`: `RTQName` shapes (ns value on stack).
            self.gen_value(fr, base)?;
            self.gen_value(fr, x)?;
            if let Some(k) = &q.computed {
                self.gen_value(fr, k)?;
                let mn = self.pool.multiname(if q.is_attr {
                    Multiname::RTQNameLA
                } else {
                    Multiname::RTQNameL
                });
                fr.op1(OP_GETPROPERTY, mn, -2);
            } else {
                let n = self.pool.string(q.name.as_deref().unwrap_or("*"));
                let mn = self.pool.multiname(if q.is_attr {
                    Multiname::RTQNameA { name: n }
                } else {
                    Multiname::RTQName { name: n }
                });
                fr.op1(OP_GETPROPERTY, mn, -1);
            }
        } else if let Some(qual) = self.bare_ns_qualifier(fr, q) {
            // `obj.ns::name`: base, namespace value, `RTQName` load.
            self.gen_value(fr, base)?;
            self.emit_ns_value(fr, &qual);
            let rtq = self.rtq_name_mn(q);
            fr.op1(OP_GETPROPERTY, rtq, -1);
        } else if let Some(k) = &q.computed {
            // `@[e]` / `ns::[e]`: late-name shapes over the public set.
            self.gen_value(fr, base)?;
            self.gen_value(fr, k)?;
            let pns = self.pool.public_ns();
            let set = self.pool.ns_set(&[pns]);
            let mn = self.pool.multiname(if q.is_attr {
                Multiname::MultinameLA { ns_set: set }
            } else {
                Multiname::MultinameL { ns_set: set }
            });
            fr.op1(OP_GETPROPERTY, mn, -1);
        } else {
            // Dynamic receivers (`x.b.@id` on XML) take the scope-set
            // (attribute) multiname; static receivers keep the QName.
            let mn = match (&q.name, q.qualifier.is_none()) {
                (Some(name), true) if self.receiver_is_dynamic(fr, base, name) => self
                    .scope_set_mn(name, q.is_attr)
                    .unwrap_or_else(|| self.qualified_mn(fr, q)),
                _ => self.qualified_mn(fr, q),
            };
            self.gen_value(fr, base)?;
            fr.op1(OP_GETPROPERTY, mn, 0);
        }
        Ok(())
    }

    pub(super) fn gen_qualified_load(&mut self, fr: &mut Frame, q: &A::Qualified) -> Result<()> {
        // Filter predicate bare qualified (`@id`, `ns::x`): dynamic
        // scope-set lexical load on the `with` object chain.
        if fr.filter_depth > 0
            && q.computed.is_none()
            && let Some(name) = &q.name
            && let Some(mn) = self.scope_set_mn(name, q.is_attr)
        {
            Self::emit_getlex(fr, mn);
            return Ok(());
        }
        // Bare string-literal-qualified load: static
        // plain-`Namespace(uri)` QName (`FlowAnalyzer.java:323-327`).
        if let Some(mn) = self.literal_ns_qname(q) {
            Self::emit_getlex(fr, mn);
            return Ok(());
        }
        // Bare `NS::x` with a class-body namespace definition: static
        // QName load off `this` in the definition's namespace.
        if self.is_class_def_qualifier(fr, q) {
            let mn = self.qualified_mn(fr, q);
            fr.getlocal(0);
            fr.op1(OP_GETPROPERTY, mn, 0);
            return Ok(());
        }
        // Bare `ns::x` with a known namespace: namespace value, holder
        // search (`findpropstrict RTQName`), namespace value again, then
        // the `RTQName` load off the holder.
        if let Some(qual) = self.bare_ns_qualifier(fr, q) {
            self.emit_ns_value(fr, &qual);
            let rtq = self.rtq_name_mn(q);
            fr.op1(OP_FINDPROPSTRICT, rtq, 0); // pops the namespace, pushes the holder
            self.emit_ns_value(fr, &qual);
            fr.op1(OP_GETPROPERTY, rtq, -1);
            return Ok(());
        }
        // Bare `ns::x` in value position: static-unknown qualifiers fall back
        // to the public name (see module docs).
        if let Some(x) = &q.qualifier
            && !matches!(x.kind, A::ExprKind::Ident(_))
        {
            self.gen_value(fr, x)?;
            fr.op0(OP_POP, -1);
        }
        if let Some(k) = &q.computed {
            let obj = self.qname_public("Object");
            Self::emit_getlex(fr, obj);
            self.gen_value(fr, k)?;
            let pns = self.pool.public_ns();
            let set = self.pool.ns_set(&[pns]);
            let mn = self.pool.multiname(if q.is_attr {
                Multiname::MultinameLA { ns_set: set }
            } else {
                Multiname::MultinameL { ns_set: set }
            });
            fr.op1(OP_GETPROPERTY, mn, -1);
            return Ok(());
        }
        let name = q.name.clone().unwrap_or_else(|| "*".to_string());
        let mn = self.prop_mn(&name, q.is_attr);
        Self::emit_getlex(fr, mn);
        Ok(())
    }
}
