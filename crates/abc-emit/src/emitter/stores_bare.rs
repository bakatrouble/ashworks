//! Bare-name loads/stores and store shapes: own/inherited member
//! resolution for bare targets and `this.name` stores.

use super::StoreShape;
use super::frame::Frame;
use ash_abc_core::op::{
    OP_FINDPROPERTY, OP_FINDPROPSTRICT, OP_GETPROPERTY, OP_INITPROPERTY, OP_SETPROPERTY,
};

impl super::Emitter<'_> {
    /// Load a resolved bare name (locals handled by callers): own members
    /// (`this`/scope), inherited (scope search), else unfolded `getlex`.
    pub(super) fn gen_bare_load(&mut self, fr: &mut Frame, name: &str) {
        if self.captured_var(name).is_some() {
            // Captured lexical reference: single `getlex` on the
            // package-internal name (found on an enclosing activation).
            self.gen_captured_load(fr, name);
        } else if let Some(m) = self.own_member(name) {
            // Non-strict: unresolved over the scope set (the operand
            // shape/opcodes stay; only the multiname changes).
            let mn = self
                .nostrict_ident_mn(name)
                .unwrap_or_else(|| self.own_mn(&m));
            // Inside nested closures bare member names resolve through
            // the captured scope chain, not `this` (reference `getlex`
            // after the peephole fuse).
            if m.is_static || self.cur_static || self.fn_depth > 0 {
                fr.op1(OP_FINDPROPSTRICT, mn, 1);
                fr.op1(OP_GETPROPERTY, mn, 0);
            } else {
                fr.getlocal(0);
                fr.op1(OP_GETPROPERTY, mn, 0);
            }
        } else if let Some((dotted, m)) = self.chain_member(name) {
            let mn = self
                .nostrict_ident_mn(name)
                .unwrap_or_else(|| self.inherited_mn(&dotted, &m));
            fr.op1(OP_FINDPROPSTRICT, mn, 1);
            fr.op1(OP_GETPROPERTY, mn, 0);
        } else {
            // Explicit-import resolution (`FlexVersion` loads as
            // `QName(mx.core, FlexVersion)`, not the public fallback).
            let qn = self.bare_global_mn(name);
            Self::emit_getlex(fr, qn);
        }
    }

    /// Store shape for a bare-name target (locals handled by callers).
    pub(super) fn bare_store_shape(&mut self, name: &str) -> StoreShape {
        if self.captured_var(name).is_some() {
            let mn = self.internal_qname(name);
            return StoreShape::ScopeSetStrict(mn);
        }
        if let Some(m) = self.own_member(name) {
            if m.is_static || self.cur_static {
                let mn = self
                    .nostrict_ident_mn(name)
                    .unwrap_or_else(|| self.own_mn(&m));
                return StoreShape::ScopeSet(mn);
            }
            // Nested closures resolve bare member stores through the
            // scope chain (`findpropstrict` + `initproperty`).
            if self.fn_depth > 0 {
                let mn = self
                    .nostrict_ident_mn(name)
                    .unwrap_or_else(|| self.own_mn(&m));
                return StoreShape::ScopeInit(mn);
            }
            return StoreShape::ThisInit(name.to_string());
        }
        if let Some((dotted, m)) = self.chain_member(name) {
            let mn = self
                .nostrict_ident_mn(name)
                .unwrap_or_else(|| self.inherited_mn(&dotted, &m));
            if m.is_static || self.cur_static {
                return StoreShape::ScopeSet(mn);
            }
            return StoreShape::ScopeInit(mn);
        }
        if let Some(shape) = self.external_store_shape(name) {
            return shape;
        }
        // Unresolved bare store: `-strict=false` resolves over the
        // scope set plus any explicit import of the name.
        match self.nostrict_ident_mn(name) {
            Some(mn) => StoreShape::ScopeSet(mn),
            None => StoreShape::ScopeSet(self.qname_public(name)),
        }
    }

    /// Emit the object/scope preamble for a store shape; the caller emits
    /// the value next, then [`Emitter::emit_store_for_shape`].
    pub(super) fn store_head(fr: &mut Frame, shape: &StoreShape) {
        match shape {
            StoreShape::ThisInit(_) | StoreShape::ThisSet(_) => {
                fr.getlocal(0);
            }
            StoreShape::ScopeInit(mn) | StoreShape::ScopeSet(mn) => {
                fr.op1(OP_FINDPROPERTY, *mn, 1);
            }
            StoreShape::ScopeSetStrict(mn) => {
                // `OP_FINDPROPERTY` is byte 0x5e (the `findpropstrict`
                // opcode; the constants are swapped in `op.rs`).
                fr.op1(OP_FINDPROPERTY, *mn, 1);
            }
        }
    }

    /// Multiname for a `this.name` store: own member, else inherited
    /// member, else the public name. Inside a nested closure `this`
    /// is untyped in the reference: the scope-set form wins.
    pub(super) fn this_member_mn(&mut self, name: &str) -> u32 {
        // Non-strict (or nested closure, where `this` is untyped):
        // every `this.name` resolves over the scope set.
        if let Some(mn) = self.nostrict_scope_mn(name) {
            return mn;
        }
        if self.fn_depth > 0
            && let Some(mn) = self.scope_set_mn(name, false)
        {
            return mn;
        }
        match self.own_member(name) {
            Some(m) => self.own_mn(&m),
            None => match self.chain_member(name) {
                Some((dotted, m)) => self.inherited_mn(&dotted, &m),
                None => self.prop_mn(name, false),
            },
        }
    }

    /// Emit the store op for a shape (value on top, object below),
    /// interning member multinames now (after the value's entries).
    pub(super) fn emit_store_for_shape(&mut self, fr: &mut Frame, shape: &StoreShape) {
        match shape {
            StoreShape::ThisInit(name) => {
                let mn = self.this_member_mn(name);
                fr.op1(OP_INITPROPERTY, mn, -2);
            }
            StoreShape::ThisSet(name) => {
                let mn = self.this_member_mn(name);
                fr.op1(OP_SETPROPERTY, mn, -2);
            }
            StoreShape::ScopeInit(mn) => {
                fr.op1(OP_INITPROPERTY, *mn, -2);
            }
            StoreShape::ScopeSet(mn) | StoreShape::ScopeSetStrict(mn) => {
                fr.op1(OP_SETPROPERTY, *mn, -2);
            }
        }
    }
}
