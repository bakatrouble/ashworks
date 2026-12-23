//! Expression codegen in value mode: the `gen_value` dispatch.
//!
//! Literal pools (`literals`), structured values and sequences
//! (`structured`) and ternaries (`conditional`) live in the child
//! modules.

mod conditional;
mod literals;
mod structured;

use super::Result;
use super::frame::Frame;
use ash_abc_core::op::{
    OP_ASTYPE, OP_ASTYPELATE, OP_COERCE, OP_CONSTRUCT, OP_CONVERT_O, OP_CONVERT_S,
    OP_FINDPROPSTRICT, OP_GETGLOBALSCOPE, OP_GETPROPERTY, OP_GETSLOT, OP_HASNEXT, OP_INSTANCEOF,
    OP_ISTYPELATE, OP_NEWARRAY, OP_NEWOBJECT, OP_POP, OP_PUSHFALSE, OP_PUSHNAN, OP_PUSHNULL,
    OP_PUSHSTRING, OP_PUSHTRUE, OP_PUSHUNDEFINED,
};
use ash_asc_parser::ast as A;

impl super::Emitter<'_> {
    #[expect(
        clippy::cognitive_complexity,
        reason = "flat one-to-one dispatch over asc-frontend ExprKind mirroring the reference expression emitter"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "one match arm per ExprKind; splitting would scatter the dispatch the reference keeps in a single switch"
    )]
    pub(super) fn gen_value(&mut self, fr: &mut Frame, e: &A::Expr) -> Result<()> {
        // `omit-trace-statements`: the reference parser drops bare
        // `trace(...)` calls in any position (verified in value
        // position too), emitting no code for the call or its args.
        if self.omit_trace && super::statements::is_bare_trace_call(e) {
            return Ok(());
        }
        // Per-node debug position (`CodeGenerator.checkFeature` sets the
        // position for every node evaluation, `CodeGenerator.java:4964`):
        // mark dirty here; the flush lands before the next flushing op
        // in the frame (`Frame::dbg_before_op`), never before a bare
        // `pushstring`.
        self.dbg_set_line(fr, e.span.line);
        match &e.kind {
            A::ExprKind::Null => fr.op0(OP_PUSHNULL, 1),
            A::ExprKind::Bool(true) => fr.op0(OP_PUSHTRUE, 1),
            A::ExprKind::Bool(false) => fr.op0(OP_PUSHFALSE, 1),
            A::ExprKind::Number(raw) | A::ExprKind::Decimal(raw) => {
                self.gen_number(fr, raw, e.span)?;
            }
            A::ExprKind::Str(s) => {
                let i = self.pool.string(s);
                fr.op1(OP_PUSHSTRING, i, 1);
            }
            A::ExprKind::Regex { pattern, flags } => {
                let re = self.qname_public("RegExp");
                Self::emit_getlex(fr, re);
                let p = self.pool.string(pattern);
                fr.op1(OP_PUSHSTRING, p, 1);
                if flags.is_empty() {
                    fr.op1(OP_CONSTRUCT, 1, -1);
                } else {
                    let fl = self.pool.string(flags);
                    fr.op1(OP_PUSHSTRING, fl, 1);
                    fr.op1(OP_CONSTRUCT, 2, -2);
                }
            }
            A::ExprKind::Xml { root, is_list } => self.gen_xml_value(fr, root, *is_list)?,
            A::ExprKind::Vector { ty, items } => self.gen_vector_value(fr, ty, items)?,
            A::ExprKind::Box(x) => self.gen_value(fr, x)?,
            A::ExprKind::Coerce { expr, target } => {
                self.gen_value(fr, expr)?;
                let mn = self.type_to_mn(target);
                if mn != 0 {
                    fr.op1(OP_COERCE, mn, 0);
                }
            }
            A::ExprKind::ToObject(x) => {
                self.gen_value(fr, x)?;
                fr.op0(OP_CONVERT_O, 0);
            }
            A::ExprKind::Iterator(it) => {
                self.gen_value(fr, &it.object)?;
                self.gen_value(fr, &it.index)?;
                fr.op0(OP_HASNEXT, -1);
            }
            // Synthesized-only kinds (never parser output): opaque
            // text and `undefined` push undefined; NaN flavours push
            // NaN (the decimal-kind distinction survives only on a
            // printer path, never in compiled output); decimal text
            // rides the number ladder; pseudo-call args evaluate for
            // side effects, then the `§§` result reads as undefined.
            A::ExprKind::Error(_)
            | A::ExprKind::RawText(_)
            | A::ExprKind::Placeholder(_)
            | A::ExprKind::Undefined => {
                fr.op0(OP_PUSHUNDEFINED, 1);
            }
            A::ExprKind::NaN | A::ExprKind::DecimalNaN => fr.op0(OP_PUSHNAN, 1),
            A::ExprKind::PseudoCall { args, .. } => {
                for arg in args {
                    self.gen_value(fr, arg)?;
                }
                for _ in args {
                    fr.op0(OP_POP, -1);
                }
                fr.op0(OP_PUSHUNDEFINED, 1);
            }
            A::ExprKind::Array(items) => {
                for it in items {
                    self.gen_value(fr, it)?;
                }
                let n = items.len() as u32;
                fr.op1(OP_NEWARRAY, n, 1 - n as i32);
            }
            A::ExprKind::Object(fields) => {
                // Reference: string/numeric literal keys are converted
                // (`convert.s`); identifier keys push bare.
                for (k, v) in fields {
                    match k {
                        A::ObjectKey::Ident(s) => {
                            let i = self.pool.string(s);
                            fr.op1(OP_PUSHSTRING, i, 1);
                        }
                        A::ObjectKey::Str(s) => {
                            let i = self.pool.string(s);
                            fr.op1(OP_PUSHSTRING, i, 1);
                            fr.op0(OP_CONVERT_S, 0);
                        }
                        A::ObjectKey::Num(raw) => {
                            self.gen_number(fr, raw, e.span)?;
                            fr.op0(OP_CONVERT_S, 0);
                        }
                        A::ObjectKey::Computed { expr, .. } => {
                            self.gen_value(fr, expr)?;
                            fr.op0(OP_CONVERT_S, 0);
                        }
                    }
                    self.gen_value(fr, v)?;
                }
                let n = fields.len() as u32;
                fr.op1(OP_NEWOBJECT, n, 1 - 2 * n as i32);
            }
            A::ExprKind::Function(f) => self.gen_function_value(fr, f)?,
            A::ExprKind::Ident(name) => self.gen_ident_value(fr, name),
            A::ExprKind::This | A::ExprKind::Super => fr.getlocal(0),
            A::ExprKind::Member { base, selector } => {
                // Fully-qualified class load (`mx.core.FlexVersion` in
                // value position): getlex on the resolved QName.
                if matches!(selector.kind, A::SelectorKind::Name(_))
                    && let Some(dotted) = self.dotted_class_name(fr, e)
                {
                    let (ns_uri, short) = self.resolve_type_name(&dotted);
                    let qn = if ns_uri.is_empty() {
                        self.qname_public(&short)
                    } else {
                        self.pool.qname_package(&ns_uri, &short)
                    };
                    Self::emit_getlex(fr, qn);
                } else {
                    self.gen_member_load(fr, base, selector)?;
                }
            }
            A::ExprKind::Qualified(q) => self.gen_qualified_load(fr, q)?,
            A::ExprKind::Call { callee, args } => self.gen_call(fr, callee, args)?,
            A::ExprKind::New { callee, args } => self.gen_new(fr, callee, args)?,
            A::ExprKind::Assign { op, target, value } => {
                self.gen_assign_value(fr, *op, target, value)?;
            }
            A::ExprKind::Binary { op, left, right } => self.gen_binary(fr, *op, left, right)?,
            A::ExprKind::Unary { op, operand } => self.gen_unary_value(fr, *op, operand)?,
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.gen_conditional_value(fr, cond, then_branch, else_branch)?;
            }
            A::ExprKind::Paren(items) => self.gen_paren_seq(fr, items)?,
            A::ExprKind::Delete(x) => {
                self.gen_delete(fr, x)?;
            }
            A::ExprKind::Void(x) => {
                // Literal-number operands are not evaluated at all
                // (reference `UnaryExpressionNode` VOID_TOKEN case);
                // other operands evaluate for effect, then pop.
                if !matches!(x.kind, A::ExprKind::Number(_)) {
                    self.gen_value(fr, x)?;
                    fr.op0(OP_POP, -1);
                }
                fr.op0(OP_PUSHUNDEFINED, 1);
            }
            A::ExprKind::As { value, ty } => {
                // `x as T` always takes the late form (`BINARY_AsLateOp`):
                // the type resolves like a property (name-first), then
                // `astypelate`. Parameterized types keep the static
                // `TypeName` shape (approximation); `*`/missing types keep
                // the value. The enclosing class itself resolves through
                // its script slot (`getglobalscope; getslot`).
                self.gen_value(fr, value)?;
                if ty.args().is_empty() {
                    if self.gen_enclosing_class_rhs(fr, ty) {
                        fr.op0(OP_ASTYPELATE, -1);
                    } else if let Some(mn) = self.late_type_mn(ty) {
                        fr.op1(OP_FINDPROPSTRICT, mn, 1);
                        fr.op1(OP_GETPROPERTY, mn, 0);
                        fr.op0(OP_ASTYPELATE, -1);
                    }
                } else {
                    let mn = self.type_to_mn(ty);
                    if mn != 0 {
                        fr.op1(OP_ASTYPE, mn, 0);
                    }
                }
            }
            A::ExprKind::Is { value, ty } => self.gen_is_check(fr, value, ty)?,
            A::ExprKind::InstanceOf { value, ty } => {
                self.gen_value(fr, value)?;
                if !self.gen_enclosing_class_rhs(fr, ty) {
                    let mn = self.type_to_mn(ty);
                    self.gen_multiname_value(fr, mn)?;
                }
                fr.op0(OP_INSTANCEOF, -1);
            }
        }
        Ok(())
    }

    /// Enclosing-class type RHS (`x is Main` inside `Main`): the
    /// reference loads the class through its script slot
    /// (`getglobalscope; getslot`) instead of a name lookup.
    /// Returns whether the slot form was emitted.
    fn gen_enclosing_class_rhs(&mut self, fr: &mut Frame, ty: &A::TypeRef) -> bool {
        if !ty.args().is_empty() || ty.is_star() {
            return false;
        }
        let Some(cur) = &self.cur_class else {
            return false;
        };
        if !ty.is_name(&cur.short) {
            return false;
        }
        let Some(base_name) = ty.last_segment() else {
            return false;
        };
        if fr.locals.contains_key(&base_name)
            || fr.act_slot_map.contains_key(&base_name)
            || self.captured_var(&base_name).is_some()
        {
            return false;
        }
        let Some(&slot) = self.script_slots.get(&base_name) else {
            return false;
        };
        fr.op0(OP_GETGLOBALSCOPE, 1);
        fr.op1(OP_GETSLOT, slot, 0);
        true
    }

    /// `is` check in the late form (`BINARY_IsLateOp`): the type resolves
    /// like a property (name-first), then `istypelate`. A missing type
    /// (`*`/unresolvable) pushes `false`. Parameterized types build the
    /// type value (e.g. `Vector.<int>` applytype) and check late.
    fn gen_is_check(&mut self, fr: &mut Frame, value: &A::Expr, ty: &A::TypeRef) -> Result<()> {
        self.gen_value(fr, value)?;
        if self.gen_enclosing_class_rhs(fr, ty) {
            fr.op0(OP_ISTYPELATE, -1);
        } else if !ty.args().is_empty() {
            let mn = self.type_to_mn(ty);
            if mn != 0 {
                self.gen_multiname_value(fr, mn)?;
                fr.op0(OP_ISTYPELATE, -1);
            } else {
                fr.op0(OP_POP, -1);
                fr.op0(OP_PUSHFALSE, 1);
            }
        } else if let Some(mn) = self.late_type_mn(ty) {
            fr.op1(OP_FINDPROPSTRICT, mn, 1);
            fr.op1(OP_GETPROPERTY, mn, 0);
            fr.op0(OP_ISTYPELATE, -1);
        } else {
            fr.op0(OP_POP, -1);
            fr.op0(OP_PUSHFALSE, 1);
        }
        Ok(())
    }
}
