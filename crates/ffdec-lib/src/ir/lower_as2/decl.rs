// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2-only IR forms: register stores, variable declarations,
//! functions, classes, interfaces, strict mode, and the
//! `for-in` / `ifFrameLoaded` / `tellTarget` statements.

use std::collections::HashMap;

use ash_ast::as2::ast::{
    self as ast, ClassMember, ClassMemberAttribute, Declaration, ForCondition, Function,
    FunctionArgument, FunctionSignature, FunctionType,
};
use ash_ast::as2::span::{Span, Spanned};

use super::Lower;
use super::assign::{assign_op, declare_stmt};
use super::stmt::loop_name;
use crate::ir::shape::{self, Prec};
use crate::ir::tokens::set_value_inner;
use crate::ir::{As2ClassMemberKind, ExprKind, ExprRef, Stmt};

#[expect(clippy::too_many_arguments, reason = "mirrors the As2Store IR fields")]
fn store_kind(
    lower: &Lower<'_>,
    whole: &ExprRef,
    name: &str,
    define: bool,
    temporary: bool,
    hide_value: bool,
    value: Option<&ExprRef>,
    compound: Option<&str>,
    compound_value: Option<&ExprRef>,
) -> ast::Expr {
    if temporary {
        return value.map_or_else(|| ast::Expr::raw_text(String::new()), |v| lower.expr(v));
    }
    if define {
        // `var name …` has no AS2 expression form.
        return lower.raw_expr(whole);
    }
    match (compound, value) {
        (Some(op), _) => match assign_op(op) {
            Some(op) => ast::Expr::binary(
                op,
                ast::Expr::ident(name),
                compound_value
                    .map_or_else(|| ast::Expr::raw_text(String::new()), |v| lower.expr(v)),
            ),
            None => lower.raw_expr(whole),
        },
        (None, Some(value)) if !hide_value => ast::Expr::binary(
            ast::BinaryOperator::Assign,
            ast::Expr::ident(name),
            lower.expr(set_value_inner(value, None)),
        ),
        (None, _) => ast::Expr::ident(name),
    }
}

impl Lower<'_> {
    /// AS2-only expression in expression position.
    pub(super) fn as2_expr(&self, expr: &ExprRef) -> ast::Expr {
        match &expr.kind {
            ExprKind::As2Store {
                name,
                define,
                temporary,
                hide_value,
                value,
                compound,
                compound_value,
            } => store_kind(
                self,
                expr,
                name,
                *define,
                *temporary,
                *hide_value,
                value.as_ref(),
                compound.as_deref(),
                compound_value.as_ref(),
            ),
            ExprKind::As2Function {
                name,
                getter,
                setter,
                params,
                body,
            } => self.function_expr(expr, name.as_deref(), *getter, *setter, params, body),
            ExprKind::As2StrictMode { mode } if *mode != 1 => {
                ast::Expr::pseudo_call("§§strict", vec![ast::Expr::integer(*mode)])
            }
            _ => self.raw_expr(expr),
        }
    }

    /// AS2-only expression in statement position (declared and
    /// declaration-shaped forms lift to statements).
    pub(super) fn decl_expr_stmt(&self, stmt: &Stmt, expr: &ExprRef) -> ast::Statement {
        match &expr.kind {
            ExprKind::As2Store {
                name,
                define,
                temporary,
                hide_value,
                value,
                compound,
                compound_value,
            } => {
                if *temporary {
                    let inner = store_kind(
                        self,
                        expr,
                        name,
                        false,
                        true,
                        *hide_value,
                        value.as_ref(),
                        compound.as_deref(),
                        compound_value.as_ref(),
                    );
                    return Spanned::expr_stmt(inner);
                }
                if *define {
                    if compound.is_some() {
                        // `Declare` has no compound form.
                        return self.raw_stmt(stmt);
                    }
                    let init = if *hide_value {
                        None
                    } else {
                        value.as_ref().map(|v| self.expr(set_value_inner(v, None)))
                    };
                    return declare_stmt(name.to_string(), None, init);
                }
                let inner = store_kind(
                    self,
                    expr,
                    name,
                    false,
                    false,
                    *hide_value,
                    value.as_ref(),
                    compound.as_deref(),
                    compound_value.as_ref(),
                );
                Spanned::expr_stmt(inner)
            }
            ExprKind::As2VarDecl { name, value } => {
                let name_text = super::expr_source(self.ctx(), name);
                declare_stmt(name_text, None, value.as_ref().map(|v| self.expr(v)))
            }
            ExprKind::As2StrictMode { mode: 1 } => ast::Statement::raw_text("#strict"),
            ExprKind::As2Function { .. } | ExprKind::As2StrictMode { .. } => {
                Spanned::expr_stmt(self.expr(expr))
            }
            ExprKind::As2Class {
                name,
                extends,
                implements,
                members,
                uninitialized,
            } => self.class_stmt(
                stmt,
                name,
                extends.as_ref(),
                implements,
                members,
                uninitialized,
            ),
            ExprKind::As2Interface { name, supers } => self.interface_stmt(name, supers),
            _ => Spanned::expr_stmt(self.expr(expr)),
        }
    }

    /// `function [get|set] name(params) { body }` expression
    /// (raw fallback when getter and setter are both set: the
    /// AS2 `FunctionType` is single-valued).
    pub(super) fn function_expr(
        &self,
        whole: &ExprRef,
        name: Option<&str>,
        getter: bool,
        setter: bool,
        params: &[std::rc::Rc<str>],
        body: &[Stmt],
    ) -> ast::Expr {
        if getter && setter {
            return self.raw_expr(whole);
        }
        let function_type = if getter {
            FunctionType::Getter
        } else if setter {
            FunctionType::Setter
        } else {
            FunctionType::Regular
        };
        let function = Function {
            signature: FunctionSignature {
                name: name.map(|n| Spanned::new(Span::default(), n.to_string())),
                args: params
                    .iter()
                    .map(|param| FunctionArgument {
                        name: param.to_string(),
                        type_name: None,
                    })
                    .collect(),
                return_type: None,
                function_type,
            },
            body: self.stmts(body),
        };
        Spanned::new(Span::default(), ast::ExprKind::Function(function))
    }

    /// `class Name extends Base implements A, B { members }`.
    fn class_stmt(
        &self,
        whole: &Stmt,
        name: &ExprRef,
        extends: Option<&ExprRef>,
        implements: &[ExprRef],
        members: &[crate::ir::As2ClassMember],
        uninitialized: &[std::rc::Rc<str>],
    ) -> ast::Statement {
        let mut lowered_members: Vec<(Spanned<ClassMember>, HashMap<ClassMemberAttribute, Span>)> =
            Vec::new();
        for member in members {
            let mut attrs: HashMap<ClassMemberAttribute, Span> = HashMap::new();
            if member.static_ {
                attrs.insert(ClassMemberAttribute::Static, Span::default());
            }
            let kind = match &member.kind {
                As2ClassMemberKind::Function(f) => {
                    let ExprKind::As2Function {
                        name: fname,
                        getter,
                        setter,
                        params,
                        body,
                    } = &f.kind
                    else {
                        return self.raw_stmt(whole);
                    };
                    if *getter && *setter {
                        return self.raw_stmt(whole);
                    }
                    let function_type = if *getter {
                        FunctionType::Getter
                    } else if *setter {
                        FunctionType::Setter
                    } else {
                        FunctionType::Regular
                    };
                    ClassMember::Function(Function {
                        signature: FunctionSignature {
                            name: fname
                                .as_ref()
                                .map(|n| Spanned::new(Span::default(), n.to_string())),
                            args: params
                                .iter()
                                .map(|param| FunctionArgument {
                                    name: param.to_string(),
                                    type_name: None,
                                })
                                .collect(),
                            return_type: None,
                            function_type,
                        },
                        body: self.stmts(body),
                    })
                }
                As2ClassMemberKind::Var(var_name) => ClassMember::Variable(Declaration {
                    name: Spanned::new(Span::default(), var_name.to_string()),
                    value: None,
                    type_name: None,
                }),
            };
            lowered_members.push((Spanned::new(Span::default(), kind), attrs));
        }
        for var_name in uninitialized {
            lowered_members.push((
                Spanned::new(
                    Span::default(),
                    ClassMember::Variable(Declaration {
                        name: Spanned::new(Span::default(), var_name.to_string()),
                        value: None,
                        type_name: None,
                    }),
                ),
                HashMap::new(),
            ));
        }
        Spanned::new(
            Span::default(),
            ast::StatementKind::Class {
                name: Spanned::new(Span::default(), super::expr_source(self.ctx(), name)),
                extends: extends
                    .map(|e| Spanned::new(Span::default(), super::expr_source(self.ctx(), e))),
                implements: implements
                    .iter()
                    .map(|i| Spanned::new(Span::default(), super::expr_source(self.ctx(), i)))
                    .collect(),
                members: lowered_members,
            },
        )
    }

    /// `interface Name extends A, B { }` (the AS2 `extends`
    /// slot is one string; the joined supers print verbatim).
    fn interface_stmt(&self, name: &ExprRef, supers: &[ExprRef]) -> ast::Statement {
        let extends = if supers.is_empty() {
            None
        } else {
            let joined = supers
                .iter()
                .map(|s| super::expr_source(self.ctx(), s))
                .collect::<Vec<_>>()
                .join(", ");
            Some(Spanned::new(Span::default(), joined))
        };
        Spanned::new(
            Span::default(),
            ast::StatementKind::Interface {
                name: Spanned::new(Span::default(), super::expr_source(self.ctx(), name)),
                extends,
                body: Vec::new(),
            },
        )
    }

    /// AS2 `for([var] x in obj) { body }` statement.
    pub(super) fn as2_for_in_stmt(
        &self,
        whole: &Stmt,
        define: bool,
        variable: Option<&ExprRef>,
        obj: &ExprRef,
        body: &[Stmt],
        label: Option<i64>,
    ) -> ast::Statement {
        let Some(variable) = variable else {
            return self.raw_stmt(whole);
        };
        let variable_text = super::expr_source(self.ctx(), variable);
        if variable_text.is_empty() {
            return self.raw_stmt(whole);
        }
        let collection = if shape::precedence(obj) > Prec::Primary {
            Self::paren(self.expr(obj))
        } else {
            self.expr(obj)
        };
        let stmt = Spanned::new(
            Span::default(),
            ast::StatementKind::ForIn {
                condition: ForCondition::Enumerate {
                    variable: variable_text,
                    declare: define,
                    object: collection,
                },
                body: Box::new(Spanned::block(self.stmts(body))),
            },
        );
        match label {
            Some(id) => Spanned::labeled(loop_name(id), stmt),
            None => stmt,
        }
    }

    /// AS2 `ifFrameLoaded(frame) { body }` statement.
    pub(super) fn if_frame_loaded_stmt(&self, frame: &ExprRef, body: &[Stmt]) -> ast::Statement {
        Spanned::new(
            Span::default(),
            ast::StatementKind::WaitForFrame {
                frame: self.try_expr(frame, "", false),
                scene: None,
                if_loaded: Box::new(Spanned::block(self.stmts(body))),
            },
        )
    }

    /// AS2 `tellTarget(target) { body }` statement.
    pub(super) fn tell_target_stmt(&self, target: &ExprRef, body: &[Stmt]) -> ast::Statement {
        Spanned::new(
            Span::default(),
            ast::StatementKind::TellTarget {
                target: self.try_expr(target, "", false),
                body: Box::new(Spanned::block(self.stmts(body))),
            },
        )
    }
}
