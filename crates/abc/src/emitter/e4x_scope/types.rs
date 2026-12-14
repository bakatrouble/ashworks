//! Static receiver-type resolution for member/call shapes.

use super::super::TRAIT_METHOD;
use super::super::frame::Frame;
use asc_frontend::ast as A;

impl super::super::Emitter<'_> {
    /// Static type of a receiver expression, as far as the emitter can
    /// see it: declared locals/slots, literals, `new`, member/call
    /// results on known bases (builtin-class method returns, E4X
    /// navigation, same-file slot types). `None` = unknown (the caller
    /// keeps the static/public shape). Drives builtin-namespace and
    /// scope-set multiname choices for chained receivers
    /// (`s.split(",").join("-")`, `x.text().length()`, `"abc".replace(…)`).
    #[allow(
        clippy::match_same_arms,
        reason = "arms mirror the reference type-name tables per shape"
    )]
    pub(in crate::emitter) fn expr_static_type(
        &self,
        fr: &Frame,
        e: &A::Expr,
    ) -> Option<A::TypeExpression> {
        let simple = |base: &str| Some(A::TypeExpression::simple(base.to_string(), e.span));
        match &e.kind {
            A::ExprKind::Ident(_) => self.receiver_declared_type(fr, e),
            A::ExprKind::Str(_) => simple("String"),
            A::ExprKind::Bool(_) => simple("Boolean"),
            A::ExprKind::Number(raw) => {
                let r = raw.trim();
                if r.bytes().any(|b| matches!(b, b'.' | b'e' | b'E')) {
                    simple("Number")
                } else {
                    simple("int")
                }
            }
            A::ExprKind::Paren(items) => match items.last() {
                Some(last) => self.expr_static_type(fr, last),
                None => None,
            },
            A::ExprKind::Xml { is_list, .. } => simple(if *is_list { "XMLList" } else { "XML" }),
            A::ExprKind::Array(_) => simple("Array"),
            A::ExprKind::Object(_) => simple("Object"),
            A::ExprKind::Regex { .. } => simple("RegExp"),
            A::ExprKind::Function(_) => simple("Function"),
            A::ExprKind::Vector { ty, .. } => Some(A::TypeExpression {
                base: "Vector".to_string(),
                args: vec![ty.clone()],
                nullable: false,
                span: e.span,
            }),
            A::ExprKind::New { callee, .. } => match &callee.kind {
                A::ExprKind::Ident(name) => simple(name),
                A::ExprKind::Member { base, selector } => match (&selector.kind, &base.kind) {
                    (A::SelectorKind::ApplyType(types), A::ExprKind::Ident(id))
                        if id == "Vector" =>
                    {
                        Some(A::TypeExpression {
                            base: "Vector".to_string(),
                            args: types.clone(),
                            nullable: false,
                            span: e.span,
                        })
                    }
                    _ => None,
                },
                _ => None,
            },
            A::ExprKind::Member { base, selector } => {
                self.member_result_type(fr, base, selector, e.span)
            }
            A::ExprKind::Call { callee, .. } => self.call_result_type(fr, callee, e.span),
            A::ExprKind::As { ty, .. } => Some(ty.clone()),
            A::ExprKind::Is { .. } | A::ExprKind::InstanceOf { .. } => simple("Boolean"),
            A::ExprKind::Unary {
                op: A::UnOp::Typeof,
                ..
            } => simple("String"),
            A::ExprKind::Unary {
                op: A::UnOp::Not, ..
            } => simple("Boolean"),
            A::ExprKind::Binary {
                op:
                    A::BinOp::And
                    | A::BinOp::Or
                    | A::BinOp::EqEq
                    | A::BinOp::EqEqEq
                    | A::BinOp::BangEq
                    | A::BinOp::BangEqEq
                    | A::BinOp::Lt
                    | A::BinOp::LtEq
                    | A::BinOp::Gt
                    | A::BinOp::GtEq
                    | A::BinOp::In,
                ..
            } => simple("Boolean"),
            A::ExprKind::Conditional {
                then_branch,
                else_branch,
                ..
            } => {
                let t = Self::branch_type_name(fr, then_branch);
                let el = Self::branch_type_name(fr, else_branch);
                match (t, el) {
                    (Some(a), Some(b)) if a == b && a != "Null" => simple(&a),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Static type of a call result: builtin-class method returns,
    /// E4X navigation calls, conversion calls, same-file slot-typed
    /// members; `None` when unknown.
    #[allow(
        clippy::match_same_arms,
        reason = "arms mirror the reference type-name tables per shape"
    )]
    fn call_result_type(
        &self,
        fr: &Frame,
        callee: &A::Expr,
        span: asc_frontend::lexer::Span,
    ) -> Option<A::TypeExpression> {
        let simple = |base: &str| Some(A::TypeExpression::simple(base.to_string(), span));
        match &callee.kind {
            A::ExprKind::Ident(name)
                if matches!(
                    name.as_str(),
                    "String" | "Number" | "Boolean" | "int" | "uint"
                ) =>
            {
                simple(name)
            }
            // Conversion call `Type(expr)`: the result carries the
            // named type when it resolves to a known class/interface
            // (same-file, cross-unit, or library). Bound locals/params
            // are values, never conversions.
            A::ExprKind::Ident(name)
                if !fr.locals.contains_key(name)
                    && !fr.act_slot_map.contains_key(name)
                    && !fr.local_types.contains_key(name)
                    && self.is_known_type_name(name) =>
            {
                simple(name)
            }
            A::ExprKind::Member { base, selector } => {
                let A::SelectorKind::Name(m) = &selector.kind else {
                    return self.member_result_type(fr, base, selector, span);
                };
                // `this.method(…)` (incl. synthesized dispatchers like
                // `hasEventListener():Boolean`): the declared return of
                // the own/inherited method (`expr_static_type` has no
                // `this` type); library-base methods resolve through
                // the harvested chain returns like bare calls — boolean
                // coercion fires only when the actual type is not
                // already Boolean (`CodeGenerator.java:4261-4266`).
                if matches!(base.kind, A::ExprKind::This) {
                    if let Some(own) = self.own_member(m) {
                        return own.ret.clone();
                    }
                    if let Some((_, inherited)) = self.chain_member(m) {
                        return inherited.ret.clone();
                    }
                    return self.external_cur_member_type(m, span);
                }
                let bty = self.static_call_receiver_type(fr, base)?;
                if let Some(rt) = Self::builtin_method_return(&bty, m) {
                    return Some(match rt {
                        "Vector" => A::TypeExpression {
                            base: "Vector".to_string(),
                            args: bty.args.clone(),
                            nullable: false,
                            span,
                        },
                        other => A::TypeExpression::simple(other.to_string(), span),
                    });
                }
                match bty.base.as_str() {
                    "XML" => match m.as_str() {
                        "name" => simple("XMLName"),
                        "toXMLString" | "toString" => simple("String"),
                        "valueOf" => simple("XML"),
                        _ => simple("XMLList"),
                    },
                    "XMLList" => match m.as_str() {
                        "length" => simple("int"),
                        "toXMLString" | "toString" => simple("String"),
                        _ => simple("XMLList"),
                    },
                    "Object" if bty.args.is_empty() => {
                        Some(A::TypeExpression::simple("*".to_string(), span))
                    }
                    _ => self
                        .known_method_return(&bty.base, m)
                        .or_else(|| self.library_method_return(&bty.base, m, span)),
                }
            }
            // Bare own/inherited method call (`getSM().init()`): the
            // declared return types chained receivers. Non-method
            // members (fields called as functions) stay unknown.
            A::ExprKind::Ident(name)
                if !fr.locals.contains_key(name)
                    && !fr.act_slot_map.contains_key(name)
                    && !fr.local_types.contains_key(name) =>
            {
                self.bare_call_result_type(name, span)
            }
            _ => None,
        }
    }

    /// Declared return of a bare own/inherited method call
    /// (`getSM().init()` chained receivers): same-file methods keep
    /// their `ret`; non-method members (fields called as functions)
    /// stay unknown; external members walk the base-chain harvest.
    fn bare_call_result_type(
        &self,
        name: &str,
        span: asc_frontend::lexer::Span,
    ) -> Option<A::TypeExpression> {
        if let Some(m) = self.own_member(name) {
            return (m.kind == TRAIT_METHOD).then(|| m.ret.clone()).flatten();
        }
        if let Some((_, m)) = self.chain_member(name) {
            return (m.kind == TRAIT_METHOD).then(|| m.ret.clone()).flatten();
        }
        self.external_cur_member_type(name, span)
    }

    /// Static type of a member-access result by receiver base type.
    fn member_result_type(
        &self,
        fr: &Frame,
        base: &A::Expr,
        selector: &A::Selector,
        span: asc_frontend::lexer::Span,
    ) -> Option<A::TypeExpression> {
        let simple = |base: &str| Some(A::TypeExpression::simple(base.to_string(), span));
        if matches!(base.kind, A::ExprKind::This)
            && let A::SelectorKind::Name(n) = &selector.kind
        {
            return self.member_value_type(n, span);
        }
        let bty = match self.expr_static_type(fr, base) {
            Some(ty) => ty,
            None => {
                // A bare compiled-library class name has no receiver value
                // type; its declared members come from the library census.
                if let A::ExprKind::Ident(name) = &base.kind
                    && self.is_known_type_name(name)
                {
                    let (pkg, short) = self.resolve_type_name(name);
                    A::TypeExpression::simple(
                        if pkg.is_empty() {
                            short
                        } else {
                            format!("{pkg}.{short}")
                        },
                        span,
                    )
                } else {
                    return None;
                }
            }
        };
        if bty.is_star() {
            return Some(A::TypeExpression::simple("*".to_string(), span));
        }
        match &selector.kind {
            A::SelectorKind::Name(n) => match bty.base.as_str() {
                "XML" | "XMLList" => simple("XMLList"),
                "Object" if bty.args.is_empty() => {
                    Some(A::TypeExpression::simple("*".to_string(), span))
                }
                _ => self
                    .known_member_type(&bty.base, n)
                    .or_else(|| self.library_member_type(&bty.base, n, span)),
            },
            A::SelectorKind::Computed(_) => match bty.base.as_str() {
                "XML" | "XMLList" => simple("XML"),
                _ => Some(A::TypeExpression::simple("*".to_string(), span)),
            },
            A::SelectorKind::Descendants(_) => match bty.base.as_str() {
                "XML" | "XMLList" => simple("XMLList"),
                _ => Some(A::TypeExpression::simple("*".to_string(), span)),
            },
            A::SelectorKind::Filter(_) => simple("XMLList"),
            A::SelectorKind::Qualified(q) => match &q.name {
                Some(n) => match bty.base.as_str() {
                    "XML" | "XMLList" if bty.args.is_empty() => {
                        Some(A::TypeExpression::simple("*".to_string(), span))
                    }
                    _ => self
                        .known_member_type(&bty.base, n)
                        .or_else(|| self.library_member_type(&bty.base, n, span)),
                },
                None => Some(A::TypeExpression::simple("*".to_string(), span)),
            },
            A::SelectorKind::ApplyType(_) => None,
        }
    }

    /// Declared slot/const type of `name` on a same-file class (walking
    /// same-file bases), when known.
    fn known_member_type(&self, ty_base: &str, name: &str) -> Option<A::TypeExpression> {
        let (pkg, short) = self.resolve_type_name(ty_base);
        let mut cur = if pkg.is_empty() {
            short.clone()
        } else {
            format!("{pkg}.{short}")
        };
        let mut seen = std::collections::HashSet::new();
        loop {
            if !seen.insert(cur.clone()) {
                return None;
            }
            if let Some(members) = self.same_file_members.get(&cur)
                && let Some(m) = members.iter().find(|m| m.name == name)
            {
                return m.ty.clone();
            }
            match self.same_file_bases.get(&cur) {
                Some(Some(base)) => cur = base.clone(),
                _ => return None,
            }
        }
    }

    /// Whether a member access on `base` resolves dynamically (scope-set
    /// multiname) rather than to a declared trait: `XML`/`XMLList` and
    /// plain `Object` receivers always; `*` (untyped) receivers always;
    /// `dynamic`-class receivers when the member is not declared on
    /// the class (same-file, other-unit, or compiled-library chain —
    /// an unbound dotref emits `SetProperty` over the used namespace
    /// set, `CodeGenerator.java:1276-1311`).
    pub(in crate::emitter) fn receiver_is_dynamic(
        &self,
        fr: &Frame,
        base: &A::Expr,
        name: &str,
    ) -> bool {
        let Some(ty) = self.expr_static_type(fr, base) else {
            return false;
        };
        if ty.is_star() {
            return true;
        }
        match ty.base.as_str() {
            "XML" | "XMLList" | "XMLName" | "Object" => ty.args.is_empty(),
            _ => {
                let (pkg, short) = self.resolve_type_name(&ty.base.clone());
                let dotted = if pkg.is_empty() {
                    short.clone()
                } else {
                    format!("{pkg}.{short}")
                };
                let is_dynamic = self.dynamic_classes.contains(&dotted)
                    || self.ext_classes.dynamic.contains(&dotted)
                    || self.ext_classes.dynamic.contains(&short)
                    || self
                        .chain_src
                        .is_some_and(|src| src.is_library_dynamic(&dotted));
                is_dynamic
                    && !self.class_has_member(&dotted, name)
                    && !self.class_has_member(&short, name)
                    && self
                        .chain_src
                        .is_none_or(|src| src.library_member_info(&dotted, name).is_none())
            }
        }
    }

    /// A qualified member load whose namespace is not brought into scope
    /// (`mx_internal::_bindings`, without `use namespace mx_internal`) has
    /// no static type here; the reference resolves calls on it over the
    /// class scope set (probed: `concat` becomes a Multiname over the
    /// binding scope set, not a public QName).
    pub(in crate::emitter) fn unscoped_qualified_receiver(
        &self,
        fr: &Frame,
        base: &A::Expr,
    ) -> bool {
        let qualified = matches!(&base.kind, A::ExprKind::Qualified(_))
            || matches!(
                &base.kind,
                A::ExprKind::Member { selector, .. }
                    if matches!(selector.kind, A::SelectorKind::Qualified(_))
            );
        qualified && self.expr_static_type(fr, base).is_none()
    }

    /// Dynamic (scope-set) multiname for `base.name`, or `None` when the
    /// access resolves statically.
    pub(in crate::emitter) fn dynamic_prop_mn(
        &mut self,
        fr: &Frame,
        base: &A::Expr,
        name: &str,
    ) -> Option<u32> {
        if fr.filter_depth > 0 || self.receiver_is_dynamic(fr, base, name) {
            return self.scope_set_mn(name, false);
        }
        None
    }
}
