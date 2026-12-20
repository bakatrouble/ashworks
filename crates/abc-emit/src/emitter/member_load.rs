//! Member-load multiname resolution for `.name` selectors:
//! `this` loads and other-receiver loads (see `e4x.rs`).

use super::frame::Frame;
use ash_asc_parser::ast as A;

impl super::Emitter<'_> {
    /// `this.x` load multiname: member multinames (own, else
    /// inherited, else public fallback). Inside a nested closure
    /// the reference types `this` untyped, and under
    /// `-strict=false` every name stays unresolved: both take the
    /// scope-set form.
    pub(super) fn this_load_mn(&mut self, n: &str) -> u32 {
        if self.fn_depth > 0 {
            return self
                .scope_set_mn(n, false)
                .unwrap_or_else(|| self.prop_mn(n, false));
        }
        if let Some(mn) = self.nostrict_scope_mn(n) {
            return mn;
        }
        match self.own_member(n) {
            Some(m) => self.own_mn(&m),
            None => match self.chain_member(n) {
                Some((dotted, m)) => self.inherited_mn(&dotted, &m),
                None => self.prop_mn(n, false),
            },
        }
    }

    /// Other-receiver `.x` load multiname (receiver already
    /// evaluated): private/own-class, interface, builtin and
    /// dynamic shapes, else the public QName; non-strict stays
    /// unresolved over the enclosing class scope set.
    pub(super) fn other_load_mn(&mut self, fr: &Frame, base: &A::Expr, n: &str) -> u32 {
        if n == "*" {
            return self.any_name_scope_mn();
        }
        if let Some(mn) = self.nostrict_scope_mn(n) {
            return mn;
        }
        self.own_class_private_mn(fr, base, n)
            .or_else(|| self.interface_member_mn(fr, base, n))
            .or_else(|| self.builtin_method_mn(fr, base, n))
            .or_else(|| self.dynamic_prop_mn(fr, base, n))
            .unwrap_or_else(|| self.prop_mn(n, false))
    }
}
