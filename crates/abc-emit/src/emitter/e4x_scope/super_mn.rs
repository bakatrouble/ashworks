//! `super` access/call multinames: scope-set forms for
//! `Object`-superclass named selectors and computed selectors.

use super::super::frame::Frame;
use ash_abc_core::constant_pool::Multiname;
use ash_asc_parser::ast as A;

impl super::super::Emitter<'_> {
    /// Whether the enclosing class's direct superclass is `Object`
    /// (implicit or explicit): the reference uses a scope-set
    /// multiname with `Protected("Object")` for `super` member
    /// accesses/calls only in that case (probe-verified).
    fn direct_super_is_object(&self) -> bool {
        let Some(cur) = &self.cur_class else {
            return false;
        };
        let dotted = super::super::namespaces::qualify_pkg(&cur.pkg_uri, &cur.short);
        match self.same_file_bases.get(&dotted) {
            Some(None) => true,
            Some(Some(base)) => {
                let resolved = if base.contains(['.', ':']) {
                    super::super::namespaces::dotted_qname(base, &cur.pkg_uri, &self.same_file)
                } else {
                    self.imports.explicit.get(base).cloned().unwrap_or_else(|| {
                        super::super::namespaces::dotted_qname(base, &cur.pkg_uri, &self.same_file)
                    })
                };
                resolved == "Object"
            }
            None => false,
        }
    }

    /// Multiname for a `super` access/call: scope-set form with
    /// `Protected("Object")` for named selectors on an `Object`
    /// superclass, scope `MultinameL` for computed selectors, plain
    /// selector multiname otherwise.
    pub(in crate::emitter) fn super_selector_mn(
        &mut self,
        fr: &Frame,
        sel: &A::Selector,
    ) -> super::Result<u32> {
        match &sel.kind {
            // Non-strict: every named `super` access resolves over
            // the scope set with the direct superclass's protected
            // namespace entry (probe-verified); strict keeps the
            // Object-superclass-only scope shape below.
            A::SelectorKind::Name(name) if !self.strict => {
                let ids = self.super_scope_ns_ids();
                match ids {
                    Some(ids) => {
                        let set = self.pool.ns_set(&ids);
                        let n = self.pool.string(name);
                        Ok(self.pool.multiname(Multiname::Multiname {
                            name: n,
                            ns_set: set,
                        }))
                    }
                    None => self.selector_mn(fr, sel),
                }
            }
            A::SelectorKind::Name(name) if self.direct_super_is_object() => {
                let ids = self.scope_ns_ids_for_super_protected(true);
                match ids {
                    Some(ids) => {
                        let set = self.pool.ns_set(&ids);
                        let n = self.pool.string(name);
                        Ok(self.pool.multiname(Multiname::Multiname {
                            name: n,
                            ns_set: set,
                        }))
                    }
                    None => self.selector_mn(fr, sel),
                }
            }
            A::SelectorKind::Computed(_) => {
                let set = self.e4x_scope_ns_set().unwrap_or_else(|| {
                    let pns = self.pool.public_ns();
                    self.pool.ns_set(&[pns])
                });
                Ok(self.pool.multiname(Multiname::MultinameL { ns_set: set }))
            }
            _ => self.selector_mn(fr, sel),
        }
    }
}
