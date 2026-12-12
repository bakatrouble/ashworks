//! Store shapes: object-first and scope stores for names, members and qualified targets.

use super::frame::{Frame, FrameKind};
use super::{Result, StoreShape, err};
use crate::op::{
    OP_COERCE_A, OP_DUP, OP_FINDPROPERTY, OP_FINDPROPSTRICT, OP_GETPROPERTY, OP_GETSCOPEOBJECT,
    OP_INITPROPERTY, OP_SETPROPERTY, OP_SETSLOT, OP_SETSUPER,
};
use asc_frontend::ast as A;

impl super::Emitter<'_> {
    /// Void store: the value is already on the stack; store into `target`.
    pub(super) fn gen_store_void(&mut self, fr: &mut Frame, target: &A::Expr) -> Result<()> {
        match &target.kind {
            A::ExprKind::Ident(name) => {
                if let Some(&slot) = fr.act_slot_map.get(name) {
                    let t = fr.tmp();
                    fr.setlocal(t);
                    fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
                    fr.getlocal(t);
                    fr.op1(OP_SETSLOT, slot, -2);
                    fr.free_tmp(t);
                } else if let Some(&r) = fr.locals.get(name) {
                    fr.setlocal(r);
                } else {
                    // `findprop*` scope must sit below the value: spill
                    // via a temp (no `dup_x` in AVM2).
                    let shape = self.bare_store_shape(name);
                    let t = fr.tmp();
                    fr.setlocal(t);
                    Self::store_head(fr, &shape);
                    fr.getlocal(t);
                    self.store_tail(fr, &shape);
                    fr.free_tmp(t);
                }
            }
            A::ExprKind::Member { base, selector } => {
                self.gen_member_store(fr, base, selector)?;
            }
            A::ExprKind::Qualified(q) => {
                if let Some(qual) = self.bare_ns_qualifier(fr, q) {
                    // Value on top: spill, holder search, namespace, reload.
                    let t = fr.tmp();
                    fr.setlocal(t);
                    self.emit_ns_value(fr, &qual);
                    let rtq = self.rtq_name_mn(q);
                    fr.op1(OP_FINDPROPSTRICT, rtq, 0); // pops the namespace, pushes the holder
                    self.emit_ns_value(fr, &qual);
                    fr.getlocal(t);
                    fr.op1(OP_SETPROPERTY, rtq, -3);
                    fr.free_tmp(t);
                } else {
                    let t = fr.tmp();
                    fr.setlocal(t);
                    let mn = self.qualified_mn(q);
                    fr.op1(OP_FINDPROPSTRICT, mn, 1);
                    fr.getlocal(t);
                    fr.op1(OP_SETPROPERTY, mn, -2);
                    fr.free_tmp(t);
                }
            }
            _ => return Err(err("invalid assignment target")),
        }
        Ok(())
    }

    /// Store the stack top into `target` (pops it).
    pub(super) fn gen_store_top(&mut self, fr: &mut Frame, target: &A::Expr) -> Result<()> {
        match &target.kind {
            A::ExprKind::Ident(name) => {
                if let Some(&slot) = fr.act_slot_map.get(name) {
                    let t = fr.tmp();
                    fr.setlocal(t);
                    fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
                    fr.getlocal(t);
                    fr.op1(OP_SETSLOT, slot, -2);
                    fr.free_tmp(t);
                } else if let Some(&r) = fr.locals.get(name) {
                    fr.setlocal(r);
                } else {
                    // Value-context member store: spill, resolve, reload.
                    let shape = self.bare_store_shape(name);
                    let t = fr.tmp();
                    fr.setlocal(t);
                    Self::store_head(fr, &shape);
                    fr.getlocal(t);
                    self.store_tail(fr, &shape);
                    fr.free_tmp(t);
                }
                Ok(())
            }
            A::ExprKind::Member { base, selector } => {
                let t = fr.tmp();
                fr.setlocal(t);
                self.gen_member_store_with(fr, base, selector, t)?;
                fr.free_tmp(t);
                Ok(())
            }
            A::ExprKind::Qualified(q) => {
                if let Some(qual) = self.bare_ns_qualifier(fr, q) {
                    let t = fr.tmp();
                    fr.setlocal(t);
                    self.emit_ns_value(fr, &qual);
                    let rtq = self.rtq_name_mn(q);
                    fr.op1(OP_FINDPROPSTRICT, rtq, 0); // pops the namespace, pushes the holder
                    self.emit_ns_value(fr, &qual);
                    fr.getlocal(t);
                    fr.op1(OP_SETPROPERTY, rtq, -3);
                    fr.free_tmp(t);
                } else {
                    let t = fr.tmp();
                    fr.setlocal(t);
                    let mn = self.qualified_mn(q);
                    fr.op1(OP_FINDPROPSTRICT, mn, 1);
                    fr.getlocal(t);
                    fr.op1(OP_SETPROPERTY, mn, -2);
                    fr.free_tmp(t);
                }
                Ok(())
            }
            _ => Err(err("invalid assignment target")),
        }
    }

    /// Unfolded `getlex mn` (`-optimize=false` never emits `0x60`):
    /// `findpropstrict mn` + `getproperty mn`. Net stack `+1`, same as
    /// `getlex`, but byte-identical to the reference.
    pub(super) fn emit_getlex(fr: &mut Frame, mn: u32) {
        fr.op1(OP_FINDPROPSTRICT, mn, 1);
        fr.op1(OP_GETPROPERTY, mn, 0);
    }

    /// Load a resolved bare name (locals handled by callers): own members
    /// (`this`/scope), inherited (scope search), else unfolded `getlex`.
    pub(super) fn gen_bare_load(&mut self, fr: &mut Frame, name: &str) {
        if self.captured_var(name).is_some() {
            // Captured lexical reference: single `getlex` on the
            // package-internal name (found on an enclosing activation).
            self.gen_captured_load(fr, name);
        } else if let Some(m) = self.own_member(name) {
            let mn = self.own_mn(&m);
            if m.is_static || self.cur_static {
                fr.op1(OP_FINDPROPSTRICT, mn, 1);
                fr.op1(OP_GETPROPERTY, mn, 0);
            } else {
                fr.getlocal(0);
                fr.op1(OP_GETPROPERTY, mn, 0);
            }
        } else if let Some((dotted, m)) = self.chain_member(name) {
            let mn = self.inherited_mn(&dotted, &m);
            fr.op1(OP_FINDPROPSTRICT, mn, 1);
            fr.op1(OP_GETPROPERTY, mn, 0);
        } else {
            // Explicit-import resolution (`FlexVersion` loads as
            // `QName(mx.core, FlexVersion)`, not the public fallback).
            let qn = self.bare_global_mn(name);
            Self::emit_getlex(fr, qn);
        }
    }

    /// Store shape for a bare-name target. Callers handle locals/params
    /// (registers) first; this covers members and globals. Bare instance
    /// stores initialize, everything else sets.
    pub(super) fn bare_store_shape(&mut self, name: &str) -> StoreShape {
        if self.captured_var(name).is_some() {
            let mn = self.internal_qname(name);
            return StoreShape::ScopeSetStrict(mn);
        }
        if let Some(m) = self.own_member(name) {
            if m.is_static || self.cur_static {
                return StoreShape::ScopeSet(self.own_mn(&m));
            }
            return StoreShape::ThisInit(name.to_string());
        }
        if let Some((dotted, m)) = self.chain_member(name) {
            let mn = self.inherited_mn(&dotted, &m);
            if m.is_static || self.cur_static {
                return StoreShape::ScopeSet(mn);
            }
            return StoreShape::ScopeInit(mn);
        }
        StoreShape::ScopeSet(self.qname_public(name))
    }

    /// Emit the object/scope preamble for a store shape; the caller emits
    /// the value next, then [`Emitter::store_tail`].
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
    /// member, else the public name.
    fn this_member_mn(&mut self, name: &str) -> u32 {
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
    pub(super) fn store_tail(&mut self, fr: &mut Frame, shape: &StoreShape) {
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

    /// Convert the stack top for a store into a typed local (no-op for
    /// untyped/dynamic locals and unknown names).
    pub(super) fn convert_local(&mut self, fr: &mut Frame, name: &str) {
        if let Some(ty) = fr.local_types.get(name).cloned() {
            self.convert_to_type(fr, &ty);
        } else if fr.locals.contains_key(name) || fr.act_slot_map.contains_key(name) {
            // `*`/untyped declared locals still check the store type:
            // the reference emits `coerce_a` (verified on assign/incr).
            fr.op0(OP_COERCE_A, 0);
        }
    }

    /// Expected type for a plain-assignment target: the declared local /
    /// activation-slot type, the `this` member type, else `*`. Carried
    /// into a top-level ternary RHS for its branch conversions.
    fn assign_expected_ty(&self, fr: &Frame, target: &A::Expr) -> A::TypeExpression {
        match &target.kind {
            A::ExprKind::Ident(name) => fr
                .local_types
                .get(name)
                .cloned()
                .or_else(|| {
                    fr.act_slot_list
                        .iter()
                        .find(|s| &s.name == name)
                        .and_then(|s| s.ty.clone())
                })
                .unwrap_or_else(|| Self::star_ty(target)),
            A::ExprKind::Member { base, selector } if matches!(base.kind, A::ExprKind::This) => {
                match &selector.kind {
                    A::SelectorKind::Name(n) => {
                        self.member_type(n).unwrap_or_else(|| Self::star_ty(target))
                    }
                    _ => Self::star_ty(target),
                }
            }
            _ => Self::star_ty(target),
        }
    }

    /// Right-hand side of a plain assignment. With `keep` (value position),
    /// the raw value is duplicated into the temp first: the reference reloads
    /// that temp as the expression value, so the conversion applied for the
    /// store never reaches the value.
    fn gen_rhs(
        &mut self,
        fr: &mut Frame,
        target: &A::Expr,
        value: &A::Expr,
        keep: Option<u32>,
    ) -> Result<()> {
        let expected = self.assign_expected_ty(fr, target);
        self.gen_value_expected(fr, value, Some(expected))?;
        if let Some(t) = keep {
            fr.op0(OP_DUP, 1);
            fr.setlocal(t);
        }
        Ok(())
    }

    /// `target = value` with object-first stores (reference shapes). Without
    /// `keep` (statement position) no value is left on the stack; with it
    /// (value position) the raw value is spilled to `keep` before the store.
    pub(super) fn gen_assign_eq_stmt(
        &mut self,
        fr: &mut Frame,
        target: &A::Expr,
        value: &A::Expr,
        keep: Option<u32>,
    ) -> Result<()> {
        match &target.kind {
            A::ExprKind::Ident(name) => {
                if fr.is_catch_param(name) {
                    fr.op1(OP_GETSCOPEOBJECT, fr.act_depth + 1, 1);
                    self.gen_rhs(fr, target, value, keep)?;
                    fr.op1(OP_SETSLOT, 1, -2);
                } else if fr.with_depth > 0
                    && let Some(mn) = self.scope_set_mn(name, false)
                {
                    // `with` body: dynamic scope store (findproperty +
                    // setproperty on the scope-set multiname), no
                    // static-slot conversion.
                    fr.op1(OP_FINDPROPERTY, mn, 1);
                    self.gen_rhs(fr, target, value, keep)?;
                    fr.op1(OP_SETPROPERTY, mn, -2);
                } else if let Some(&slot) = fr.act_slot_map.get(name) {
                    fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
                    self.gen_rhs(fr, target, value, keep)?;
                    self.convert_local(fr, name);
                    fr.op1(OP_SETSLOT, slot, -2);
                } else if let Some(&r) = fr.locals.get(name) {
                    self.gen_rhs(fr, target, value, keep)?;
                    self.convert_local(fr, name);
                    fr.setlocal(r);
                } else {
                    let shape = self.bare_store_shape(name);
                    Self::store_head(fr, &shape);
                    self.gen_rhs(fr, target, value, keep)?;
                    self.store_tail(fr, &shape);
                }
                Ok(())
            }
            A::ExprKind::Member { base, selector } => {
                if matches!(base.kind, A::ExprKind::Super) {
                    fr.getlocal(0);
                    self.gen_rhs(fr, target, value, keep)?;
                    let mn = self.selector_mn(selector)?;
                    fr.op1(OP_SETSUPER, mn, -2);
                    return Ok(());
                }
                if let (A::ExprKind::This, A::SelectorKind::Name(n)) = (&base.kind, &selector.kind)
                {
                    // Constructors initialize `this` members; methods set them.
                    let shape = if fr.kind == FrameKind::Ctor {
                        StoreShape::ThisInit(n.clone())
                    } else {
                        StoreShape::ThisSet(n.clone())
                    };
                    Self::store_head(fr, &shape);
                    self.gen_rhs(fr, target, value, keep)?;
                    self.store_tail(fr, &shape);
                    return Ok(());
                }
                match &selector.kind {
                    A::SelectorKind::Name(n) => {
                        self.gen_value(fr, base)?;
                        self.gen_rhs(fr, target, value, keep)?;
                        let mn = self
                            .dynamic_prop_mn(fr, base, n)
                            .unwrap_or_else(|| self.prop_mn(n, false));
                        fr.op1(OP_SETPROPERTY, mn, -2);
                    }
                    A::SelectorKind::Computed(k) => {
                        self.gen_value(fr, base)?;
                        self.gen_value(fr, k)?;
                        self.gen_rhs(fr, target, value, keep)?;
                        let mn = self.late_scope_mn();
                        fr.op1(OP_SETPROPERTY, mn, -3);
                    }
                    _ => {
                        // `base.ns::name = value`: base, namespace, value,
                        // `RTQName` store (spilled only in value position).
                        if let A::SelectorKind::Qualified(q) = &selector.kind
                            && let Some(qual) = self.bare_ns_qualifier(fr, q)
                        {
                            self.gen_value(fr, base)?;
                            self.emit_ns_value(fr, &qual);
                            self.gen_rhs(fr, target, value, keep)?;
                            let rtq = self.rtq_name_mn(q);
                            fr.op1(OP_SETPROPERTY, rtq, -3);
                        } else {
                            // Qualified/complex shapes keep the spill path: the
                            // value is spilled to a temp, then the store reloads it.
                            self.gen_rhs(fr, target, value, keep)?;
                            let t = fr.tmp();
                            fr.setlocal(t);
                            self.gen_member_store_with(fr, base, selector, t)?;
                            fr.free_tmp(t);
                        }
                    }
                }
                Ok(())
            }
            A::ExprKind::Qualified(q) => {
                if let Some(qual) = self.bare_ns_qualifier(fr, q) {
                    // `ns::name = value`: namespace, holder search,
                    // namespace, value (dup-spilled in value position).
                    self.emit_ns_value(fr, &qual);
                    let rtq = self.rtq_name_mn(q);
                    fr.op1(OP_FINDPROPSTRICT, rtq, 0); // pops the namespace, pushes the holder
                    self.emit_ns_value(fr, &qual);
                    self.gen_rhs(fr, target, value, keep)?;
                    fr.op1(OP_SETPROPERTY, rtq, -3);
                    Ok(())
                } else {
                    self.gen_assign_value(fr, A::AssignOp::Eq, target, value)
                }
            }
            _ => self.gen_assign_value(fr, A::AssignOp::Eq, target, value),
        }
    }
}
