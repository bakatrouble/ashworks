//! Call shapes: `Vector.<T>` apply-type calls, bare/member calls and `new`.

use super::Result;
use super::frame::Frame;
use ash_abc_core::op::{
    OP_APPLYTYPE, OP_CALL, OP_CALLPROPERTY, OP_CALLPROPLEX, OP_CALLSUPER, OP_CONSTRUCT,
    OP_CONSTRUCTPROP, OP_FINDPROPSTRICT, OP_GETGLOBALSCOPE,
};
use ash_asc_parser::ast as A;

impl super::Emitter<'_> {
    pub(super) fn gen_call(
        &mut self,
        fr: &mut Frame,
        callee: &A::Expr,
        args: &[A::Expr],
    ) -> Result<()> {
        // `Vector.<T>(…)` call form: the callee leaves a type value.
        if self.try_gen_vector_call(fr, callee, args)? {
            return Ok(());
        }
        match &callee.kind {
            A::ExprKind::Ident(name) => self.gen_ident_call(fr, name, args)?,
            A::ExprKind::Member { base, selector } => {
                self.gen_member_call(fr, base, selector, args)?;
            }
            _ => {
                if self.try_gen_literal_call(fr, callee, args)? {
                    return Ok(());
                }
                if let A::ExprKind::Qualified(q) = &callee.kind
                    && self.try_gen_class_def_bare_call(fr, q, args)?
                {
                    return Ok(());
                }
                // Bare `ns::name(…)`: holder search with a spilled
                // receiver, `RTQName` load, then `call`.
                if let A::ExprKind::Qualified(q) = &callee.kind
                    && let Some(qual) = self.bare_ns_qualifier(fr, q)
                {
                    return self.gen_qualified_bare_call(fr, q, &qual, args);
                }
                self.gen_value(fr, callee)?;
                // Expression callees (IIFE, call results) run with the
                // global scope as `this` (reference `THIS_Global`).
                let global_this = match &callee.kind {
                    A::ExprKind::Function(_) | A::ExprKind::Call { .. } => true,
                    A::ExprKind::Paren(items) if items.len() == 1 => matches!(
                        items[0].kind,
                        A::ExprKind::Function(_) | A::ExprKind::Call { .. }
                    ),
                    _ => false,
                };
                if global_this {
                    fr.op0(OP_GETGLOBALSCOPE, 1);
                    for a in args {
                        self.gen_value(fr, a)?;
                    }
                    let n = args.len() as u32;
                    fr.op1(OP_CALL, n, -(n as i32) - 1);
                } else {
                    for a in args {
                        self.gen_value(fr, a)?;
                    }
                    let n = args.len() as u32;
                    fr.op1(OP_CALL, n, -(n as i32));
                }
            }
        }
        Ok(())
    }

    /// Load the `Vector` base for `Vector.<T>` construction: in a class
    /// the reference searches the scope set (with `__AS3__.vec`), not
    /// the plain `__AS3__.vec` QName used for type annotations.
    fn gen_vector_base(&mut self, fr: &mut Frame, base: &A::Expr) -> Result<()> {
        if matches!(&base.kind, A::ExprKind::Ident(name) if name == "Vector")
            && !fr.locals.contains_key("Vector")
            && !fr.act_slot_map.contains_key("Vector")
            && let Some(mn) = self.vector_scope_mn()
        {
            // Unfolded `getlex` on the scope multiname (the reference
            // `-optimize=false` output never emits a bare `0x60` here;
            // it searches with findpropstrict + getproperty).
            Self::emit_getlex(fr, mn);
            return Ok(());
        }
        // Dotted base (`__AS3__.vec.Vector.<T>`): find+get pair, not
        // the single folded load a plain dotted value takes (see
        // `gen_dotted_apply_type_base`).
        if self.gen_dotted_apply_type_base(fr, base) {
            return Ok(());
        }
        self.gen_value(fr, base)
    }

    /// `Vector.<T>(…)` call form; `Ok(true)` when the callee had that shape.
    fn try_gen_vector_call(
        &mut self,
        fr: &mut Frame,
        callee: &A::Expr,
        args: &[A::Expr],
    ) -> Result<bool> {
        if let A::ExprKind::Member { base, selector } = &callee.kind
            && let A::SelectorKind::ApplyType(types) = &selector.kind
        {
            let n = args.len() as u32;
            self.gen_vector_base(fr, base)?;
            for t in types {
                let mn = self.type_to_mn(t);
                self.gen_multiname_value(fr, mn)?;
            }
            let tn = types.len() as u32;
            fr.op1(OP_APPLYTYPE, tn, -(tn as i32));
            // Non-`new` templatized calls are closure calls with the
            // global scope as `this` (Java `CodeGenerator.java:798-802`
            // selects `DISP_CallClosure`/`THIS_Global` when `is_new` is
            // false, `:1043-1045` pushes `GetGlobalScope`, and
            // `:1085-1087` dispatches via `InvokeClosure(node.is_new,
            // size)`), not constructions: the player then runs the
            // type's call handler (e.g. `Vector.<T>(array)` copies and
            // coerces the array instead of treating it as a length).
            fr.op0(OP_GETGLOBALSCOPE, 1);
            for a in args {
                self.gen_value(fr, a)?;
            }
            fr.op1(OP_CALL, n, -(n as i32) - 1);
            return Ok(true);
        }
        Ok(false)
    }

    /// Bare-name call: local, known method (`this` or scope search), else
    /// scope search on the public name.
    fn gen_ident_call(&mut self, fr: &mut Frame, name: &str, args: &[A::Expr]) -> Result<()> {
        let n = args.len() as u32;
        if (fr.filter_depth > 0 || fr.with_depth > 0)
            && let Some(mn) = self.scope_set_mn(name, false)
        {
            // Filter predicate / `with` body call: dynamic scope
            // search + callproperty.
            fr.op1(OP_FINDPROPSTRICT, mn, 1);
            for a in args {
                self.gen_value(fr, a)?;
            }
            fr.op2(OP_CALLPROPERTY, mn, n, -(n as i32));
            return Ok(());
        }
        if let Some(&slot) = fr.act_slot_map.get(name) {
            Self::act_load(fr, slot);
            fr.op0(OP_GETGLOBALSCOPE, 1);
            for a in args {
                self.gen_value(fr, a)?;
            }
            fr.op1(OP_CALL, n, -(n as i32) - 1);
        } else if let Some(&r) = fr.locals.get(name) {
            fr.getlocal(r);
            fr.op0(OP_GETGLOBALSCOPE, 1);
            for a in args {
                self.gen_value(fr, a)?;
            }
            fr.op1(OP_CALL, n, -(n as i32) - 1);
        } else if let Some((_, is_fn)) = self.captured_var(name) {
            if is_fn {
                // Captured function declaration: scope-search call on
                // the internal name (`findpropstrict; callproperty`).
                let mn = self.internal_qname(name);
                fr.op1(OP_FINDPROPSTRICT, mn, 1);
                for a in args {
                    self.gen_value(fr, a)?;
                }
                fr.op2(OP_CALLPROPLEX, mn, n, -(n as i32));
            } else {
                self.gen_captured_load(fr, name);
                fr.op0(OP_GETGLOBALSCOPE, 1);
                for a in args {
                    self.gen_value(fr, a)?;
                }
                fr.op1(OP_CALL, n, -(n as i32) - 1);
            }
        } else if let Some((mn, this_call)) = self.bare_call_target(name) {
            // Known method: `this`-call in instance context, scope
            // search otherwise. Anything else resolves via scope.
            if this_call {
                fr.getlocal(0);
            } else {
                fr.op1(OP_FINDPROPSTRICT, mn, 1);
            }
            for a in args {
                self.gen_value(fr, a)?;
            }
            fr.op2(OP_CALLPROPERTY, mn, n, -(n as i32));
        } else {
            // Uppercase callees (type conversions) and explicitly
            // imported names (`getTimer`) resolve to the declaring
            // package QName; other bare functions keep the public shape.
            let mn = self.bare_call_mn(name);
            fr.op1(OP_FINDPROPSTRICT, mn, 1);
            for a in args {
                self.gen_value(fr, a)?;
            }
            fr.op2(OP_CALLPROPERTY, mn, n, -(n as i32));
        }
        Ok(())
    }

    /// Member call: `super`, `this.name`, or a general base object.
    fn gen_member_call(
        &mut self,
        fr: &mut Frame,
        base: &A::Expr,
        selector: &A::Selector,
        args: &[A::Expr],
    ) -> Result<()> {
        let n = args.len() as u32;
        if matches!(base.kind, A::ExprKind::Super) {
            fr.getlocal(0);
            for a in args {
                self.gen_value(fr, a)?;
            }
            let mn = self.super_selector_mn(fr, selector)?;
            fr.op2(OP_CALLSUPER, mn, n, -(n as i32));
            return Ok(());
        }
        if let (A::ExprKind::This, A::SelectorKind::Name(fname)) = (&base.kind, &selector.kind) {
            // `this.foo(...)`: member multiname straight off `this`.
            let mn = self.this_member_mn(fname);
            fr.getlocal(0);
            for a in args {
                self.gen_value(fr, a)?;
            }
            fr.op2(OP_CALLPROPERTY, mn, n, -(n as i32));
            return Ok(());
        }
        // `base.ns::name(…)`: base dup-spilled as the receiver,
        // namespace value, `RTQName` load, then `call`.
        if let A::SelectorKind::Qualified(q) = &selector.kind
            && let Some(qual) = self.bare_ns_qualifier(fr, q)
        {
            let t = self.emit_qualified_member_call(fr, base, q, &qual, args)?;
            Self::kill_call_temp(fr, t);
            return Ok(());
        }
        // `o[key](…)`: the Java backend emits a closure call with the
        // base spilled to a temp and a runtime-name property load
        // (`CodeGenerator.java:800-807,942-947,1010,1086-1087`).
        if matches!(selector.kind, A::SelectorKind::Computed(_)) {
            let t = self.emit_computed_member_call(fr, base, selector, args)?;
            Self::kill_computed_temp(fr, t);
            return Ok(());
        }
        // `pkg.Type(…)` conversion call: dotted class callee resolves
        // qualified (like `new pkg.Class(…)`), not a member call.
        if let A::SelectorKind::Name(fname) = &selector.kind
            && let Some(dotted) = self.dotted_member_class_name(fr, base, fname)
        {
            let mn = self.bare_global_mn(&dotted);
            fr.op1(OP_FINDPROPSTRICT, mn, 1);
            for a in args {
                self.gen_value(fr, a)?;
            }
            fr.op2(OP_CALLPROPERTY, mn, n, -(n as i32));
            return Ok(());
        }
        self.gen_value(fr, base)?;
        // Late-name selectors push the key after the object.
        let mut late = 0i32;
        match &selector.kind {
            A::SelectorKind::Computed(k) => {
                self.gen_value(fr, k)?;
                late = 1;
            }
            A::SelectorKind::Qualified(q) => {
                if let Some(k) = &q.computed {
                    self.gen_value(fr, k)?;
                    late = 1;
                } else if let Some(x) = &q.qualifier
                    && !matches!(x.kind, A::ExprKind::Ident(_))
                {
                    self.gen_value(fr, x)?;
                    late = 1;
                }
            }
            _ => {}
        }
        for a in args {
            self.gen_value(fr, a)?;
        }
        let mn = match &selector.kind {
            // `fn.apply(…)` / `fn.call(…)` on a Function-typed receiver
            // resolves in the builtin namespace; any other in-class
            // receiver is untyped, so the name resolves over the scope
            // namespace set (`content["x"].apply(…)`).
            A::SelectorKind::Name(fname)
                if (fname == "apply" || fname == "call") && self.receiver_is_function(fr, base) =>
            {
                self.builtin_qname(fname)
            }
            A::SelectorKind::Name(fname)
                if (fname == "apply" || fname == "call") && self.cur_class.is_some() =>
            {
                self.scope_set_mn(fname, false)
                    .unwrap_or_else(|| self.prop_mn(fname, false))
            }
            A::SelectorKind::Name(fname) => self
                .nostrict_scope_mn(fname)
                .or_else(|| self.interface_member_mn(fr, base, fname))
                .or_else(|| self.builtin_method_mn(fr, base, fname))
                .or_else(|| self.dynamic_prop_mn(fr, base, fname))
                .or_else(|| {
                    // A qualified member load whose namespace is not in
                    // scope (`mx_internal::_bindings`, without
                    // `use namespace mx_internal`) has no static type
                    // here; the reference resolves calls on it over the
                    // class scope set (probed: `concat` becomes a
                    // Multiname over the binding scope set, not a public
                    // QName). Typed-with-use receivers keep the builtin
                    // form decided above.
                    (self.unscoped_qualified_receiver(fr, base)
                        || Self::receiver_is_index_access(base))
                    .then(|| self.scope_set_mn(fname, false))
                    .flatten()
                })
                .unwrap_or_else(|| self.prop_mn(fname, false)),
            _ => self.selector_mn(fr, selector)?,
        };
        fr.op2(OP_CALLPROPERTY, mn, n, -(n as i32) - late);
        Ok(())
    }

    pub(super) fn gen_new_expr(
        &mut self,
        fr: &mut Frame,
        callee: &A::Expr,
        args: &[A::Expr],
    ) -> Result<()> {
        let n = args.len() as u32;
        match &callee.kind {
            A::ExprKind::Ident(name) => self.gen_new_ident(fr, callee, name, args, n)?,
            A::ExprKind::Member { base, selector } => {
                // `new pkg.Class(…)`: a dotted class reference resolves
                // like the identifier shape above.
                if matches!(selector.kind, A::SelectorKind::Name(_))
                    && let Some(dotted) = self.dotted_class_name(fr, callee)
                {
                    let mn = self.bare_global_mn(&dotted);
                    fr.op1(OP_FINDPROPSTRICT, mn, 1);
                    for a in args {
                        self.gen_value(fr, a)?;
                    }
                    fr.op2(OP_CONSTRUCTPROP, mn, n, -(n as i32));
                    return Ok(());
                }
                if let A::SelectorKind::ApplyType(types) = &selector.kind {
                    // `new Vector.<T>(…)`.
                    self.gen_vector_base(fr, base)?;
                    for t in types {
                        let mn = self.type_to_mn(t);
                        self.gen_multiname_value(fr, mn)?;
                    }
                    let tn = types.len() as u32;
                    fr.op1(OP_APPLYTYPE, tn, -(tn as i32));
                    for a in args {
                        self.gen_value(fr, a)?;
                    }
                    fr.op1(OP_CONSTRUCT, n, -(n as i32));
                } else {
                    // `new o.C(…)`: constructprop on the base object.
                    self.gen_value(fr, base)?;
                    for a in args {
                        self.gen_value(fr, a)?;
                    }
                    let mn = self.construct_member_mn(fr, base, selector)?;
                    fr.op2(OP_CONSTRUCTPROP, mn, n, -(n as i32));
                }
            }
            A::ExprKind::Qualified(_) => {
                if !self.try_gen_new_literal_expr(fr, callee, args)? {
                    self.gen_value(fr, callee)?;
                    for a in args {
                        self.gen_value(fr, a)?;
                    }
                    fr.op1(OP_CONSTRUCT, n, -(n as i32));
                }
            }
            _ => {
                self.gen_value(fr, callee)?;
                for a in args {
                    self.gen_value(fr, a)?;
                }
                fr.op1(OP_CONSTRUCT, n, -(n as i32));
            }
        }
        Ok(())
    }
}
