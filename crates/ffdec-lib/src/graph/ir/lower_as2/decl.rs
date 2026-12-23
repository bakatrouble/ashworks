// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2-only IR forms: register stores, variable declarations,
//! functions, classes, interfaces, strict mode, and the
//! `for-in` / `ifFrameLoaded` / `tellTarget` statements.

use crate::graph::ir::lower_as2::declare::StoreKindInputs;
use std::collections::HashMap;

use ash_ast::as2::ast::{
    self as ast, ClassMember, ClassMemberAttribute, Declaration, ForCondition, Function,
    FunctionArgument, FunctionSignature, FunctionType,
};
use ash_ast::as2::span::{Span, Spanned};

use super::Lower;
use super::assign::declare_stmt;
use super::stmt::loop_name;
use crate::graph::ir::shape::{self, Prec};
use crate::graph::ir::{As2ClassMemberKind, ExprKind, ExprRef, Stmt};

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
            } => super::declare::store_kind(&StoreKindInputs {
                lower: self,
                name,
                define: *define,
                temporary: *temporary,
                hide_value: *hide_value,
                value: value.as_ref(),
                compound: compound.as_deref(),
                compound_value: compound_value.as_ref(),
            }),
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
            ExprKind::As2StrictMode { .. } => ast::Expr::placeholder("#strict"),
            // AS3-only kinds never reach the AS2 lowerer.
            _ => ast::Expr::placeholder(String::new()),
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
                    let inner = super::declare::store_kind(&StoreKindInputs {
                        lower: self,
                        name,
                        define: false,
                        temporary: true,
                        hide_value: *hide_value,
                        value: value.as_ref(),
                        compound: compound.as_deref(),
                        compound_value: compound_value.as_ref(),
                    });
                    return Spanned::expr_stmt(inner);
                }
                if *define {
                    if *hide_value {
                        return declare_stmt(name.to_string(), None, None);
                    }
                    let init = match self.declared_init(
                        name,
                        value.as_ref(),
                        compound.as_deref().map(|op| (op, compound_value.as_ref())),
                        None,
                    ) {
                        Some(init) => Some(init),
                        None if value.is_some() => Some(ast::Expr::placeholder(format!(
                            "{name} {} {}",
                            compound.as_deref().unwrap_or(""),
                            compound_value
                                .as_ref()
                                .map_or_else(String::new, |v| self.src(v))
                        ))),
                        None => None,
                    };
                    return declare_stmt(name.to_string(), None, init);
                }
                let inner = super::declare::store_kind(&StoreKindInputs {
                    lower: self,
                    name,
                    define: false,
                    temporary: false,
                    hide_value: *hide_value,
                    value: value.as_ref(),
                    compound: compound.as_deref(),
                    compound_value: compound_value.as_ref(),
                });
                Spanned::expr_stmt(inner)
            }
            ExprKind::As2VarDecl { name, value } => {
                let name_text = super::expr_source(self.ctx(), name);
                declare_stmt(name_text, None, value.as_ref().map(|v| self.expr(v)))
            }
            ExprKind::As2StrictMode { mode: 1 } => {
                Spanned::new(Span::default(), ast::StatementKind::StrictMode)
            }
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
    /// (both flags set lowers to the `GetterSetter` form).
    pub(super) fn function_expr(
        &self,
        _whole: &ExprRef,
        name: Option<&str>,
        getter: bool,
        setter: bool,
        params: &[std::rc::Rc<str>],
        body: &[Stmt],
    ) -> ast::Expr {
        let function_type = if getter && setter {
            FunctionType::GetterSetter
        } else if getter {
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
        members: &[crate::graph::ir::As2ClassMember],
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
                        // Convert guarantees function members
                        // wrap As2Function expressions.
                        let _ = whole;
                        continue;
                    };
                    let function_type = if *getter && *setter {
                        FunctionType::GetterSetter
                    } else if *getter {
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
            let _ = whole;
            return Self::labeled(
                label,
                ast::Statement::placeholder(format!(
                    "for ( in {}) {}",
                    self.src(obj),
                    self.braced_block_string(body)
                )),
            );
        };
        let variable_text = super::expr_source(self.ctx(), variable);
        if variable_text.is_empty() {
            return Self::labeled(
                label,
                ast::Statement::placeholder(format!(
                    "for ( in {}) {}",
                    self.src(obj),
                    self.braced_block_string(body)
                )),
            );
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
