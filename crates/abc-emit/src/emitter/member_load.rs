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
    /// Constructprop operand for `new base.Name(…)`: resolves
    /// like a member load on the same receiver (`this.x` via the
    /// own-member multiname, other receivers via the load
    /// resolution) — a plain public QName here cannot reach a
    /// private own-class trait (`new this.PrivateFactory()`
    /// failed with #1069).
    pub(super) fn construct_member_mn(
        &mut self,
        fr: &Frame,
        base: &A::Expr,
        selector: &A::Selector,
    ) -> super::Result<u32> {
        match &selector.kind {
            A::SelectorKind::Name(fname) if matches!(base.kind, A::ExprKind::This) => {
                Ok(self.this_member_mn(fname))
            }
            A::SelectorKind::Name(fname) => Ok(self.other_load_mn(fr, base, fname)),
            _ => self.selector_mn(fr, selector),
        }
    }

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
