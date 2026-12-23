//! Assignment statements and member stores in void and value mode.

use super::frame::{Frame, FrameKind};
use super::{EmitError, Result};
use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::op::{
    OP_ADD, OP_BITAND, OP_BITOR, OP_BITXOR, OP_DIVIDE, OP_DUP, OP_FINDPROPERTY, OP_GETPROPERTY,
    OP_GETSCOPEOBJECT, OP_GETSLOT, OP_INITPROPERTY, OP_LSHIFT, OP_MODULO, OP_MULTIPLY, OP_POP,
    OP_RSHIFT, OP_SETPROPERTY, OP_SETSLOT, OP_SETSUPER, OP_SUBTRACT, OP_URSHIFT,
};
use ash_asc_parser::ast as A;

impl super::Emitter<'_> {
    /// Statement-position `target op= value;` (compound): load, apply,
    /// store, no reload.
    pub(super) fn gen_assign_stmt(
        &mut self,
        fr: &mut Frame,
        op: A::AssignOp,
        target: &A::Expr,
        value: &A::Expr,
    ) -> Result<()> {
        if op == A::AssignOp::Eq {
            return self.gen_assign_eq_stmt(fr, target, value, None);
        }
        if let A::ExprKind::Ident(name) = &target.kind {
            if fr.is_catch_param(name) {
                // Object-first compound into the catch object.
                fr.op1(OP_GETSCOPEOBJECT, fr.act_depth + 1, 1);
                fr.op1(OP_GETSCOPEOBJECT, fr.act_depth + 1, 1);
                fr.op1(OP_GETSLOT, 1, 0);
                self.gen_value_expected(fr, value, Some(Self::star_ty(value)))?;
                Self::emit_assign_op(fr, op);
                fr.sd(-1);
                fr.op1(OP_SETSLOT, 1, -2);
            } else if fr.with_depth > 0
                && let Some(mn) = self.scope_set_mn(name, false)
            {
                // `with` body compound: dynamic scope load/store on
                // the scope-set multiname, no slot conversion.
                fr.op1(OP_FINDPROPERTY, mn, 1);
                Self::emit_getlex(fr, mn);
                self.gen_value_expected(fr, value, Some(Self::star_ty(value)))?;
                Self::emit_assign_op(fr, op);
                fr.sd(-1);
                fr.op1(OP_SETPROPERTY, mn, -2);
            } else if let Some(&slot) = fr.act_slot_map.get(name) {
                // Object-first compound: activation object under the
                // loaded value, then the operator and `setslot`.
                fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
                Self::act_load(fr, slot);
                self.gen_value_expected(fr, value, Some(Self::star_ty(value)))?;
                Self::emit_assign_op(fr, op);
                fr.sd(-1);
                self.convert_local(fr, target);
                fr.op1(OP_SETSLOT, slot, -2);
            } else if let Some(&r) = fr.locals.get(name) {
                fr.getlocal(r);
                self.gen_value_expected(fr, value, Some(Self::star_ty(value)))?;
                Self::emit_assign_op(fr, op);
                fr.sd(-1);
                self.convert_local(fr, target);
                fr.setlocal(r);
            } else {
                let shape = self.bare_store_shape(name);
                Self::store_head(fr, &shape);
                // Reload through the same resolution the load path uses.
                self.gen_target_value(fr, target)?;
                self.gen_value_expected(fr, value, Some(Self::star_ty(value)))?;
                Self::emit_assign_op(fr, op);
                fr.sd(-1);
                self.emit_store_for_shape(fr, &shape);
            }
        } else if let A::ExprKind::Member { base, selector } = &target.kind
            && let A::SelectorKind::Name(n) = &selector.kind
            && !matches!(base.kind, A::ExprKind::Super)
        {
            // Object-first member compound (reference shape): the base
            // is evaluated twice around the load; no value spill.
            let mn = if matches!(base.kind, A::ExprKind::This) {
                self.this_member_mn(n)
            } else {
                self.member_prop_mn(fr, base, n)
            };
            self.gen_value(fr, base)?;
            self.gen_value(fr, base)?;
            fr.op1(OP_GETPROPERTY, mn, 0);
            self.gen_value_expected(fr, value, Some(Self::star_ty(value)))?;
            Self::emit_assign_op(fr, op);
            fr.sd(-1);
            // `CodeGenerator.evaluate(SetExpressionNode)` (CodeGenerator.java:1265)
            // sets `is_constinit` for `is_ctor && node.isThis()`; the selector's
            // this-flag survives compound assignment, so a constructor store to
            // a `this` member initializes even when the member is inherited
            // (`ActionBlockEmitter.SetProperty` -> `OP_initproperty`, lines 3305-3307).
            let store = if matches!(base.kind, A::ExprKind::This) && fr.kind == FrameKind::Ctor {
                OP_INITPROPERTY
            } else {
                OP_SETPROPERTY
            };
            fr.op1(store, mn, -2);
        } else {
            // Member/qualified compound targets keep the value-context
            // spill path, then pop the reloaded copy.
            self.gen_assign_value(fr, op, target, value)?;
            fr.op0(OP_POP, -1);
        }
        Ok(())
    }

    /// Load the current value of an assignable target.
    pub(super) fn gen_target_value(&mut self, fr: &mut Frame, target: &A::Expr) -> Result<()> {
        match &target.kind {
            A::ExprKind::Ident(name) => {
                if fr.is_catch_param(name) {
                    fr.op1(OP_GETSCOPEOBJECT, fr.act_depth + 1, 1);
                    fr.op1(OP_GETSLOT, 1, 0);
                } else if fr.with_depth > 0
                    && let Some(mn) = self.scope_set_mn(name, false)
                {
                    Self::emit_getlex(fr, mn);
                } else if let Some(&slot) = fr.act_slot_map.get(name) {
                    Self::act_load(fr, slot);
                } else if let Some(&r) = fr.locals.get(name) {
                    fr.getlocal(r);
                } else {
                    self.gen_bare_load(fr, name);
                }
                Ok(())
            }
            A::ExprKind::Member { base, selector } => self.gen_member_load(fr, base, selector),
            A::ExprKind::Qualified(q) => self.gen_qualified_load(fr, q),
            _ => Err(EmitError::InvalidAssignmentTarget { span: target.span }),
        }
    }

    /// Member store with the value already on the stack: spill to temp, push
    /// object (+ key), reload value, `setproperty`.
    pub(super) fn gen_member_store(
        &mut self,
        fr: &mut Frame,
        base: &A::Expr,
        sel: &A::Selector,
    ) -> Result<()> {
        let t = fr.tmp();
        fr.setlocal(t);
        self.gen_member_store_with(fr, base, sel, t)?;
        fr.free_tmp(t);
        Ok(())
    }

    /// `base.ns::name = value` in statement/value position: known
    /// package namespaces take the `RTQName` store; class-body
    /// namespace definitions take a direct static-QName store (no
    /// spill); other qualified/complex shapes keep the spill path
    /// (value spilled to a temp, then reloaded by the store).
    pub(super) fn gen_member_qualified_store_stmt(
        &mut self,
        fr: &mut Frame,
        base: &A::Expr,
        selector: &A::Selector,
        target: &A::Expr,
        value: &A::Expr,
        keep: Option<u32>,
    ) -> Result<()> {
        if let A::SelectorKind::Qualified(q) = &selector.kind
            && let Some(qual) = self.bare_ns_qualifier(fr, q)
        {
            self.gen_value(fr, base)?;
            self.emit_ns_value(fr, &qual);
            self.gen_rhs(fr, target, value, keep)?;
            let rtq = self.rtq_name_mn(q);
            fr.op1(OP_SETPROPERTY, rtq, -3);
        } else if let A::SelectorKind::Qualified(q) = &selector.kind
            && self.is_class_def_qualifier(fr, q)
        {
            self.gen_value(fr, base)?;
            self.gen_rhs(fr, target, value, keep)?;
            let mn = self.qualified_mn(fr, q);
            fr.op1(OP_SETPROPERTY, mn, -2);
        } else {
            self.gen_rhs(fr, target, value, keep)?;
            let t = fr.tmp();
            fr.setlocal(t);
            self.gen_member_store_with(fr, base, selector, t)?;
            fr.free_tmp(t);
        }
        Ok(())
    }

    pub(super) fn gen_member_store_with(
        &mut self,
        fr: &mut Frame,
        base: &A::Expr,
        sel: &A::Selector,
        val_reg: u32,
    ) -> Result<()> {
        if matches!(base.kind, A::ExprKind::Super) {
            fr.getlocal(0);
            fr.getlocal(val_reg);
            let mn = if self.strict {
                self.selector_mn(fr, sel)?
            } else {
                self.super_selector_mn(fr, sel)?
            };
            fr.op1(OP_SETSUPER, mn, -2);
            return Ok(());
        }
        match &sel.kind {
            A::SelectorKind::Name(n) => {
                // `this.x` stores use member multinames; other bases keep
                // the public shape. Inside a nested closure the reference
                // types `this` untyped: stores take the scope-set form.
                let mn = if matches!(base.kind, A::ExprKind::This) {
                    self.this_member_mn(n)
                } else {
                    self.member_prop_mn(fr, base, n)
                };
                self.gen_value(fr, base)?;
                fr.getlocal(val_reg);
                fr.op1(OP_SETPROPERTY, mn, -2);
            }
            A::SelectorKind::Computed(k) => {
                self.gen_value(fr, base)?;
                self.gen_value(fr, k)?;
                fr.getlocal(val_reg);
                let pns = self.pool.public_ns();
                let set = self.pool.ns_set(&[pns]);
                let mn = self.pool.multiname(Multiname::MultinameL { ns_set: set });
                fr.op1(OP_SETPROPERTY, mn, -3);
            }
            A::SelectorKind::Qualified(q) => {
                if let Some(qual) = self.bare_ns_qualifier(fr, q) {
                    // `base.ns::name`: base, namespace value, value,
                    // `RTQName` store (value already spilled by caller).
                    self.gen_value(fr, base)?;
                    self.emit_ns_value(fr, &qual);
                    let rtq = self.rtq_name_mn(q);
                    fr.getlocal(val_reg);
                    fr.op1(OP_SETPROPERTY, rtq, -3);
                    return Ok(());
                }
                if let Some(x) = &q.qualifier
                    && !matches!(x.kind, A::ExprKind::Ident(_))
                {
                    self.gen_value(fr, base)?;
                    self.gen_value(fr, x)?;
                    if let Some(k) = &q.computed {
                        self.gen_value(fr, k)?;
                    }
                    fr.getlocal(val_reg);
                    let mn = self.qualified_mn(fr, q);
                    // Runtime-ns shapes pop (obj, ns[, name], value).
                    fr.op1(
                        OP_SETPROPERTY,
                        mn,
                        if q.computed.is_some() { -4 } else { -3 },
                    );
                    return Ok(());
                }
                if let Some(k) = &q.computed {
                    self.gen_value(fr, base)?;
                    self.gen_value(fr, k)?;
                    fr.getlocal(val_reg);
                    let mn = self.qualified_mn(fr, q);
                    fr.op1(OP_SETPROPERTY, mn, -3);
                } else {
                    let mn = self.qualified_mn(fr, q);
                    self.gen_value(fr, base)?;
                    fr.getlocal(val_reg);
                    fr.op1(OP_SETPROPERTY, mn, -2);
                }
            }
            A::SelectorKind::Descendants(_)
            | A::SelectorKind::Filter(_)
            | A::SelectorKind::NullCond(_) => {
                return Err(EmitError::DescendantOrFilterNotAssignable { span: sel.span });
            }
            A::SelectorKind::ApplyType(_) => {
                return Err(EmitError::ApplyTypeNotAssignable { span: sel.span });
            }
        }
        Ok(())
    }

    pub(super) fn emit_assign_op(fr: &mut Frame, op: A::AssignOp) {
        let code = match op {
            A::AssignOp::Plus => OP_ADD,
            A::AssignOp::Minus => OP_SUBTRACT,
            A::AssignOp::Star => OP_MULTIPLY,
            A::AssignOp::Slash => OP_DIVIDE,
            A::AssignOp::Percent => OP_MODULO,
            A::AssignOp::Amp => OP_BITAND,
            A::AssignOp::Pipe => OP_BITOR,
            A::AssignOp::Caret => OP_BITXOR,
            A::AssignOp::Shl => OP_LSHIFT,
            A::AssignOp::Shr => OP_RSHIFT,
            A::AssignOp::ShrU => OP_URSHIFT,
            A::AssignOp::Eq => return,
        };
        fr.op0(code, 0);
    }

    /// Right-hand side of a plain assignment. With `keep` (value position),
    /// the raw value is duplicated into the temp first: the reference reloads
    /// that temp as the expression value, so the conversion applied for the
    /// store never reaches the value.
    pub(super) fn gen_rhs(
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
}
