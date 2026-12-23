// SPDX-License-Identifier: LGPL-3.0-or-later
//! Call-family lowering: calls, constructs, super forms and
//! the `§§` pseudo-calls, mirroring the token printer's
//! callee/base wrapping rules.

use ash_ast::as3::ast::{self as ast, SelectorKind};
use ash_ids::Symbol;

use super::Lower;
use super::names;
use crate::graph::ir::shape::{self, Prec, WrapSide};
use crate::graph::ir::{ExprKind, ExprRef};

impl Lower<'_> {
    /// Lowered call target: parenthesized when not primary
    /// (function references included).
    fn call_callee(&self, callee: &ExprRef) -> ast::Expr {
        let lowered = self.expr(callee);
        if (shape::precedence(callee) > Prec::Primary
            || matches!(callee.kind, ExprKind::FunctionRef { .. }))
            && !matches!(callee.kind, ExprKind::Comma(_))
        {
            Self::paren(lowered)
        } else {
            lowered
        }
    }

    /// Arguments lowered in order.
    fn args(&self, args: &[ExprRef]) -> Vec<ast::Expr> {
        args.iter().map(|arg| self.expr(arg)).collect()
    }

    /// `name(args)` pseudo-call expression.
    fn pseudo(name: &str, args: Vec<ast::Expr>) -> ast::Expr {
        ast::Expr::spanless(ast::ExprKind::PseudoCall {
            name: name.to_string(),
            args,
        })
    }

    /// Super member target (`super.name`, optionally behind a
    /// receiver prefix printed before `super`).
    /// Fallback text for a super member whose name has no
    /// plain selector-chain shape.
    fn super_display(&self, prefix: Option<&ExprRef>, name: &ExprRef) -> String {
        let name_text = Self::render_expr(&self.expr(name));
        match prefix {
            Some(prefix) => format!(
                "{}.super.{name_text}",
                Self::render_expr(&self.expr(prefix))
            ),
            None => format!("super.{name_text}"),
        }
    }

    fn super_member(&self, prefix: Option<&ExprRef>, name: &ExprRef) -> Option<ast::Expr> {
        /// Selector chain of a lowered name (`a.b.c` forms).
        fn chain_selectors(expr: &ast::Expr) -> Option<Vec<SelectorKind>> {
            match &expr.kind {
                ast::ExprKind::Ident(sym) => Some(vec![SelectorKind::Name(*sym)]),
                ast::ExprKind::Qualified(q) => Some(vec![SelectorKind::Qualified(q.clone())]),
                ast::ExprKind::Member { base, selector } => {
                    let mut selectors = chain_selectors(base)?;
                    selectors.push(selector.kind.clone());
                    Some(selectors)
                }
                _ => None,
            }
        }
        let selectors = chain_selectors(&self.expr(name))?;
        let mut result = match prefix {
            Some(prefix) => ast::Expr::spanless(ast::ExprKind::Member {
                base: Box::new(self.expr(prefix)),
                selector: ast::Selector::spanless(SelectorKind::Name(Symbol::intern("super"))),
            }),
            None => ast::Expr::spanless(ast::ExprKind::Super),
        };
        for selector in selectors {
            result = ast::Expr::spanless(ast::ExprKind::Member {
                base: Box::new(result),
                selector: ast::Selector::spanless(selector),
            });
        }
        Some(result)
    }

    /// `§§pop()` or the resolved popped value (wrapped when
    /// not primary, as the token printer groups it).
    pub(super) fn pop_expr(&self, resolved: Option<&ExprRef>) -> ast::Expr {
        match resolved {
            Some(value) => {
                let lowered = self.expr(value);
                Self::wrap_lowered(value, lowered, Prec::Primary, WrapSide::Operand)
            }
            None => Self::pseudo("§§pop", Vec::new()),
        }
    }

    /// Call/construct/super/pseudo-call family dispatch.
    pub(super) fn call_family(&self, expr: &ExprRef) -> ast::Expr {
        match &expr.kind {
            ExprKind::Call { callee, args, .. } => ast::Expr::spanless(ast::ExprKind::Call {
                callee: Box::new(self.call_callee(callee)),
                args: self.args(args),
            }),
            ExprKind::CallMethod {
                receiver,
                method,
                args,
            } => {
                // Non-plain method texts ride as verbatim
                // `Name` selectors (the token printer's
                // `{base}.{method}` spelling, byte-identical).
                let selector = names::member_selector(method, true)
                    .unwrap_or_else(|| SelectorKind::Name(Symbol::intern(method)));
                ast::Expr::spanless(ast::ExprKind::Call {
                    callee: Box::new(ast::Expr::spanless(ast::ExprKind::Member {
                        base: Box::new(self.base(receiver)),
                        selector: ast::Selector::spanless(selector),
                    })),
                    args: self.args(args),
                })
            }
            ExprKind::New { callee, args } => {
                let lowered = self.expr(callee);
                let callee_is_call = matches!(
                    callee.kind,
                    ExprKind::Call { .. }
                        | ExprKind::CallMethod { .. }
                        | ExprKind::SuperCall { .. }
                );
                let wrap = !matches!(callee.kind, ExprKind::GetDefByName { .. })
                    && (shape::precedence(callee) > Prec::Primary || callee_is_call)
                    && !matches!(callee.kind, ExprKind::Comma(_));
                ast::Expr::spanless(ast::ExprKind::New {
                    callee: Box::new(if wrap { Self::paren(lowered) } else { lowered }),
                    args: self.args(args),
                })
            }
            ExprKind::GetDefByName {
                qualified,
                ns_prefix,
                name,
            } => self.get_def_by_name(*qualified, ns_prefix.as_deref(), name),
            ExprKind::SuperMember { prefix, name } => self
                .super_member(prefix.as_ref(), name)
                .unwrap_or_else(|| Self::placeholder(&self.super_display(prefix.as_ref(), name))),
            ExprKind::SuperCall { prefix, name, args } => {
                match self.super_member(prefix.as_ref(), name) {
                    Some(callee) => ast::Expr::spanless(ast::ExprKind::Call {
                        callee: Box::new(callee),
                        args: self.args(args),
                    }),
                    None => Self::placeholder(&format!(
                        "{}({})",
                        self.super_display(prefix.as_ref(), name),
                        self.args(args)
                            .iter()
                            .map(Self::render_expr)
                            .collect::<Vec<_>>()
                            .join(", ")
                    )),
                }
            }
            _ => self.super_and_query_call(expr),
        }
    }

    /// Second dispatch group of [`Self::call_family`].
    fn super_and_query_call(&self, expr: &ExprRef) -> ast::Expr {
        match &expr.kind {
            ExprKind::SuperConstruct { prefix, args } => {
                let callee = match prefix {
                    Some(prefix) => ast::Expr::spanless(ast::ExprKind::Member {
                        base: Box::new(self.expr(prefix)),
                        selector: ast::Selector::spanless(SelectorKind::Name(Symbol::intern(
                            "super",
                        ))),
                    }),
                    None => ast::Expr::spanless(ast::ExprKind::Super),
                };
                ast::Expr::spanless(ast::ExprKind::Call {
                    callee: Box::new(callee),
                    args: self.args(args),
                })
            }
            ExprKind::FindProperty { name } => {
                Self::pseudo("§§findproperty", vec![self.expr(name)])
            }
            ExprKind::Next {
                value,
                index,
                obj,
                local_reg,
            } => match local_reg {
                Some(local) => self.expr(local),
                None => Self::pseudo(
                    if *value {
                        "§§nextvalue"
                    } else {
                        "§§nextname"
                    },
                    vec![self.expr(index), self.expr(obj)],
                ),
            },
            ExprKind::HasNext { obj, index } => {
                let operand = |value: &Option<ExprRef>| match value {
                    Some(v) => self.try_expr(v, "", false),
                    None => ast::Expr::spanless(ast::ExprKind::Null),
                };
                Self::pseudo("§§hasnext", vec![operand(obj), operand(index)])
            }
            ExprKind::CheckFilter { object } => {
                Self::pseudo("§§checkfilter", vec![self.expr(object)])
            }
            ExprKind::ApplyType { object, params } => {
                if params.is_empty() {
                    return self.expr(object);
                }
                ast::Expr::spanless(ast::ExprKind::Member {
                    base: Box::new(self.expr(object)),
                    selector: ast::Selector::spanless(SelectorKind::ApplyType(
                        params.iter().map(|p| self.expr_type_ref(p)).collect(),
                    )),
                })
            }
            ExprKind::Descendants { object, name } => self.descendants(expr, object, name),
            ExprKind::Filter { object, predicate } => ast::Expr::spanless(ast::ExprKind::Member {
                base: Box::new(self.expr(object)),
                selector: ast::Selector::spanless(SelectorKind::Filter(match &predicate.kind {
                    // The selector's own parens group the list.
                    ExprKind::Comma(items) => self.args(items),
                    _ => vec![self.expr(predicate)],
                })),
            }),
            ExprKind::Swap => Self::pseudo("§§swap", Vec::new()),
            ExprKind::Pop(resolved, _) => self.pop_expr(resolved.as_ref()),
            // AS2-only kinds never reach the AS3 lowerer.
            _ => Self::placeholder(""),
        }
    }

    /// `(getDefinitionByName(name))` construct (qualified
    /// `flash.utils.` prefix and namespace-prefix concat).
    fn get_def_by_name(
        &self,
        qualified: bool,
        ns_prefix: Option<&str>,
        name: &ExprRef,
    ) -> ast::Expr {
        fn member(base: ast::Expr, seg: &str) -> ast::Expr {
            ast::Expr::spanless(ast::ExprKind::Member {
                base: Box::new(base),
                selector: ast::Selector::spanless(SelectorKind::Name(Symbol::intern(seg))),
            })
        }
        let func = if qualified {
            member(
                member(
                    ast::Expr::spanless(ast::ExprKind::Ident(Symbol::intern("flash"))),
                    "utils",
                ),
                "getDefinitionByName",
            )
        } else {
            ast::Expr::spanless(ast::ExprKind::Ident(Symbol::intern("getDefinitionByName")))
        };
        let name_lowered = self.expr(name);
        let arg = match ns_prefix {
            Some(prefix) if !prefix.is_empty() => ast::Expr::spanless(ast::ExprKind::Binary {
                op: ast::BinOp::Add,
                left: Box::new(ast::Expr::spanless(ast::ExprKind::Str(prefix.to_string()))),
                right: Box::new(ast::Expr::spanless(ast::ExprKind::Binary {
                    op: ast::BinOp::Add,
                    left: Box::new(ast::Expr::spanless(ast::ExprKind::Str(".".to_string()))),
                    right: Box::new(name_lowered),
                })),
            }),
            _ => name_lowered,
        };
        Self::paren(ast::Expr::spanless(ast::ExprKind::Call {
            callee: Box::new(func),
            args: vec![arg],
        }))
    }

    /// `object..name` descendants access.
    fn descendants(&self, _whole: &ExprRef, object: &ExprRef, name: &ExprRef) -> ast::Expr {
        let base = self.base(object);
        // Collect the name's member-selector chain (if any).
        let mut selectors: Vec<SelectorKind> = Vec::new();
        let mut cursor = self.expr(name);
        loop {
            match cursor.kind {
                ast::ExprKind::Member {
                    selector,
                    base: inner,
                } => match selector.kind {
                    SelectorKind::Name(sym) => {
                        selectors.push(SelectorKind::Name(sym));
                        cursor = *inner;
                    }
                    other => {
                        selectors.push(other);
                        cursor = *inner;
                    }
                },
                ast::ExprKind::Ident(sym) => {
                    selectors.push(SelectorKind::Name(sym));
                    break;
                }
                ast::ExprKind::Qualified(q) => {
                    selectors.push(SelectorKind::Qualified(q));
                    break;
                }
                _ => {
                    return Self::placeholder(&format!(
                        "{}..{}",
                        Self::render_expr(&base),
                        Self::render_expr(&self.expr(name))
                    ));
                }
            }
        }
        selectors.reverse();
        let binding = SelectorKind::Name(Symbol::intern("*"));
        let (first, rest) = selectors.split_first().unwrap_or((&binding, &[]));
        let mut expr = ast::Expr::spanless(ast::ExprKind::Member {
            base: Box::new(base),
            selector: ast::Selector::spanless(SelectorKind::Descendants(Box::new(first.clone()))),
        });
        for selector in rest {
            expr = ast::Expr::spanless(ast::ExprKind::Member {
                base: Box::new(expr),
                selector: ast::Selector::spanless(selector.clone()),
            });
        }
        expr
    }
}
