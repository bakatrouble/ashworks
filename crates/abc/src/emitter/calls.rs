//! Call shapes: `Vector.<T>` apply-type calls, bare/member calls and `new`.

use super::Result;
use super::frame::Frame;
use crate::op::{
    OP_APPLYTYPE, OP_CALL, OP_CALLPROPERTY, OP_CALLSUPER, OP_CONSTRUCT, OP_CONSTRUCTPROP,
    OP_FINDPROPSTRICT, OP_GETLEX,
};
use asc_frontend::ast as A;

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
                self.gen_value(fr, callee)?;
                for a in args {
                    self.gen_value(fr, a)?;
                }
                let n = args.len() as u32;
                fr.op1(OP_CALL, n, -(n as i32));
            }
        }
        Ok(())
    }

    /// Load the `Vector` base for `Vector.<T>` construction: in a class
    /// the reference searches the scope set (with `__AS3__.vec`), not
    /// the plain `__AS3__.vec` QName used for type annotations.
    fn gen_vector_base(&mut self, fr: &mut Frame, base: &A::Expr) -> Result<()> {
        if matches!(&base.kind, A::ExprKind::Ident(name) if name == "Vector")
            && let Some(mn) = self.vector_scope_mn()
        {
            // Single `getlex` on the scope multiname (not the
            // findpropstrict+getproperty pair used for QNames).
            fr.op1(OP_GETLEX, mn, 1);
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
            for a in args {
                self.gen_value(fr, a)?;
            }
            fr.op1(OP_CONSTRUCT, n, -(n as i32));
            return Ok(true);
        }
        Ok(false)
    }

    /// Bare-name call: local, known method (`this` or scope search), else
    /// scope search on the public name.
    fn gen_ident_call(&mut self, fr: &mut Frame, name: &str, args: &[A::Expr]) -> Result<()> {
        let n = args.len() as u32;
        if let Some(&r) = fr.locals.get(name) {
            fr.getlocal(r);
            for a in args {
                self.gen_value(fr, a)?;
            }
            fr.op1(OP_CALL, n, -(n as i32));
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
            // Uppercase callees are type conversions (`IFlexModule(x)`),
            // which resolve to the imported/same-file QName; lowercase
            // names are bare functions and keep the public shape
            // (`getDefinitionByName(x)` stays `Package("")`).
            let mn = if name.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                self.bare_global_mn(name)
            } else {
                self.qname_public(name)
            };
            fr.op1(OP_FINDPROPSTRICT, mn, 1);
            for a in args {
                self.gen_value(fr, a)?;
            }
            fr.op2(OP_CALLPROPERTY, mn, n, -(n as i32));
        }
        Ok(())
    }

    /// Multiname for a general-base member call: `fn.apply(…)` /
    /// `fn.call(…)` on a Function-typed receiver resolves in the
    /// builtin namespace; inside a class any other receiver is
    /// untyped, so the name resolves over the scope namespace set
    /// (`content["x"].apply(…)`); unresolved members on Object /
    /// same-file-typed locals likewise use the scope set.
    fn member_call_mn(
        &mut self,
        fr: &Frame,
        base: &A::Expr,
        selector: &A::Selector,
    ) -> Result<u32> {
        if matches!(&selector.kind, A::SelectorKind::Name(name) if name == "apply" || name == "call")
            && self.receiver_is_function(fr, base)
        {
            let A::SelectorKind::Name(name) = &selector.kind else {
                unreachable!("checked above")
            };
            return Ok(self.builtin_qname(name));
        }
        if let A::SelectorKind::Name(name) = &selector.kind
            && (name == "apply" || name == "call")
            && self.cur_class.is_some()
            && let Some(set) = self.scope_ns_set()
        {
            let n = self.pool.string(name);
            return Ok(self
                .pool
                .multiname(crate::constant_pool::Multiname::Multiname {
                    name: n,
                    ns_set: set,
                }));
        }
        if let A::SelectorKind::Name(name) = &selector.kind
            && let Some(mn) = self.unresolved_member_mn(fr, base, name)
        {
            return Ok(mn);
        }
        self.selector_mn(selector)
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
            let mn = self.selector_mn(selector)?;
            fr.op2(OP_CALLSUPER, mn, n, -(n as i32));
            return Ok(());
        }
        if let (A::ExprKind::This, A::SelectorKind::Name(fname)) = (&base.kind, &selector.kind) {
            // `this.foo(...)`: member multiname straight off `this`.
            let mn = match self.own_member(fname) {
                Some(m) => self.own_mn(&m),
                None => match self.chain_member(fname) {
                    Some((dotted, m)) => self.inherited_mn(&dotted, &m),
                    None => self.prop_mn(fname, false),
                },
            };
            fr.getlocal(0);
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
        let mn = self.member_call_mn(fr, base, selector)?;
        fr.op2(OP_CALLPROPERTY, mn, n, -(n as i32) - late);
        Ok(())
    }

    pub(super) fn gen_new(
        &mut self,
        fr: &mut Frame,
        callee: &A::Expr,
        args: &[A::Expr],
    ) -> Result<()> {
        let n = args.len() as u32;
        match &callee.kind {
            A::ExprKind::Ident(name) => {
                // `new localClass()`: a local (or slot) holding a class
                // value constructs off the loaded value, not a scope
                // search (`new mainClass()` where `mainClass:Class`).
                let is_value = fr.locals.contains_key(name)
                    || self.own_member(name).is_some_and(|m| {
                        m.kind != super::TRAIT_METHOD
                            && m.kind != super::TRAIT_GETTER
                            && m.kind != super::TRAIT_SETTER
                    });
                if is_value {
                    self.gen_value(fr, callee)?;
                    for a in args {
                        self.gen_value(fr, a)?;
                    }
                    fr.op1(OP_CONSTRUCT, n, -(n as i32));
                    return Ok(());
                }
                // `new C(...)`: the class resolves through imports and
                // same-file classes to its qualified multiname (reference:
                // `new Widget()` with `import com.rsl.Widget` emits
                // `QName(com.rsl, Widget)` — verified byte-for-byte).
                // Unresolvable names keep the public shape. Property
                // lookup order (name first, like `FindProperty`).
                let (ns_uri, short) = self.resolve_type_name(name);
                let mn = if ns_uri.is_empty() {
                    self.qname_public(&short)
                } else {
                    self.pool.qname_name_first(&ns_uri, &short)
                };
                fr.op1(OP_FINDPROPSTRICT, mn, 1);
                for a in args {
                    self.gen_value(fr, a)?;
                }
                fr.op2(OP_CONSTRUCTPROP, mn, n, -(n as i32));
            }
            A::ExprKind::Member { base, selector } => {
                // `new pkg.Class(…)`: a dotted class reference resolves
                // like the identifier shape above.
                if matches!(selector.kind, A::SelectorKind::Name(_))
                    && let Some(dotted) = self.dotted_class_name(fr, callee)
                {
                    let (ns_uri, short) = self.resolve_type_name(&dotted);
                    let mn = if ns_uri.is_empty() {
                        self.qname_public(&short)
                    } else {
                        self.pool.qname_name_first(&ns_uri, &short)
                    };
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
                    let mn = self.selector_mn(selector)?;
                    fr.op2(OP_CONSTRUCTPROP, mn, n, -(n as i32));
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
