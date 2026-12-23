// SPDX-License-Identifier: LGPL-3.0-or-later
//! Statement lowering dispatch.

use crate::graph::ir::lower::decl::MethodStmtInputs;
use crate::graph::token_render::as3_parsed_stmt;
use ash_ast::as3::ast::{self as ast};
use ash_ids::Symbol;

use super::Lower;
use crate::graph::ir::{ExprKind, Stmt};

/// Pre-assigned loop label name (`loop<id>`).
pub(super) fn loop_symbol(id: i64) -> Symbol {
    Symbol::intern(&format!("loop{id}"))
}

/// Whether the statement renders empty (mirrors the token
/// printer's list filter).
fn stmt_is_empty(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Empty => true,
        Stmt::Text(text, _) | Stmt::ScriptEnd(text) | Stmt::CapturedDecl { text, .. } => {
            text.is_empty()
        }
        Stmt::Expr(expr) => matches!(expr.kind, ExprKind::Empty),
        _ => false,
    }
}

impl Lower<'_> {
    /// Lower a statement list: empty-rendering statements are
    /// dropped and label-less `goto` bodies spliced in, both
    /// exactly as the token printer lists them.
    pub(crate) fn stmts(&self, stmts: &[Stmt]) -> Vec<ast::Stmt> {
        let mut out: Vec<ast::Stmt> = Vec::new();
        for stmt in stmts {
            if stmt_is_empty(stmt) {
                continue;
            }
            match stmt {
                Stmt::Goto {
                    label: None,
                    body: Some(body),
                } => {
                    out.extend(self.stmts(body));
                }
                Stmt::As3InlineBody(body) => {
                    out.extend(self.method_stmts(body));
                }
                Stmt::As3Class { prefix_lines, .. } | Stmt::As3Interface { prefix_lines, .. }
                    if !prefix_lines.is_empty() =>
                {
                    out.extend(Self::prefix_stmts(prefix_lines));
                    out.push(self.stmt(stmt));
                }
                _ => out.push(self.stmt(stmt)),
            }
        }
        out
    }

    /// Lower one IR statement. Constructs without a structural
    /// mapping yet render through the token printer raw.
    pub(crate) fn stmt(&self, stmt: &Stmt) -> ast::Stmt {
        match stmt {
            Stmt::Expr(expr) => self.expr_stmt(stmt, expr),
            Stmt::AssignLocal { .. } => self.assign_local_stmt(stmt),
            Stmt::Assign {
                target,
                value,
                compound,
                ty,
                declared,
            } => {
                if *declared {
                    self.declared_assign_stmt(
                        stmt,
                        target,
                        value.as_ref(),
                        compound.as_deref().map(|op| (op, value.as_ref())),
                        ty.as_ref(),
                    )
                } else if self.is_self_slot_assign(target, value.as_ref(), compound.as_deref()) {
                    ast::Stmt::new(ast::StmtKind::Empty)
                } else {
                    match self.assign(target, value.as_ref(), compound.as_deref(), ty.as_ref()) {
                        Some(expr) => ast::Stmt::new(ast::StmtKind::Expr(expr)),
                        None => ast::Stmt::new(ast::StmtKind::Placeholder(format!(
                            "{} {}= {}",
                            Self::render_expr(&self.expr(target)),
                            compound.as_deref().unwrap_or(""),
                            value
                                .as_ref()
                                .map_or_else(String::new, |v| { Self::render_expr(&self.expr(v)) })
                        ))),
                    }
                }
            }
            Stmt::TempDecl { header, value, .. } => self.temp_decl_stmt(stmt, header, Some(value)),
            Stmt::Push { value, as_comment } => {
                if *as_comment {
                    ast::Stmt::new(ast::StmtKind::Expr(value.as_ref().map_or_else(
                        || ast::Expr::spanless(ast::ExprKind::Placeholder(String::new())),
                        |v| self.try_expr(v, "", false),
                    )))
                } else {
                    ast::Stmt::new(ast::StmtKind::Expr(ast::Expr::spanless(
                        ast::ExprKind::PseudoCall {
                            name: "§§push".to_string(),
                            args: value.iter().map(|v| self.try_expr(v, "", false)).collect(),
                        },
                    )))
                }
            }
            Stmt::Pop(resolved, _) => {
                ast::Stmt::new(ast::StmtKind::Expr(self.pop_expr(resolved.as_ref())))
            }
            Stmt::TempAssign { index, value } => ast::Stmt::new(ast::StmtKind::Expr(
                ast::Expr::spanless(ast::ExprKind::Assign {
                    op: ast::AssignOp::Eq,
                    target: Box::new(ast::Expr::spanless(ast::ExprKind::Ident(Symbol::intern(
                        &format!("_temp_{index}"),
                    )))),
                    value: Box::new(value.as_ref().map_or_else(
                        || ast::Expr::spanless(ast::ExprKind::Placeholder(String::new())),
                        |v| self.expr(v),
                    )),
                }),
            )),
            _ => self.control_flow_stmt(stmt),
        }
    }

    /// Set-local statement (declared and plain forms).
    fn assign_local_stmt(&self, stmt: &Stmt) -> ast::Stmt {
        let Stmt::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            hide_value,
            declared,
        } = stmt
        else {
            return ast::Stmt::new(ast::StmtKind::Empty);
        };
        if *declared {
            self.declared_local_stmt(
                stmt,
                *reg,
                value.as_ref(),
                compound_op
                    .as_deref()
                    .map(|op| (op, compound_value.as_ref())),
                ty.as_ref(),
            )
        } else {
            match self.assign_local(
                *reg,
                value.as_ref(),
                compound_op
                    .as_deref()
                    .map(|op| (op, compound_value.as_ref())),
                ty.as_ref(),
                *hide_value,
            ) {
                Some(expr) => ast::Stmt::new(ast::StmtKind::Expr(expr)),
                None => ast::Stmt::new(ast::StmtKind::Placeholder(format!(
                    "{} {}= {}",
                    self.ctx().reg_name(*reg),
                    compound_op.as_deref().unwrap_or(""),
                    compound_value
                        .as_ref()
                        .map_or_else(String::new, |v| Self::render_expr(&self.expr(v)))
                ))),
            }
        }
    }

    /// Second dispatch group of [`Self::stmt`].
    fn control_flow_stmt(&self, stmt: &Stmt) -> ast::Stmt {
        match stmt {
            Stmt::If {
                cond, then_, els, ..
            } => self.if_stmt(cond, then_, els),
            Stmt::While {
                cond, body, label, ..
            }
            | Stmt::UniversalLoop {
                cond, body, label, ..
            } => self.while_stmt(cond, body, *label),
            Stmt::DoWhile {
                body, cond, label, ..
            } => self.do_while_stmt(body, cond, *label),
            Stmt::For {
                init,
                cond,
                step,
                body,
                label,
                ..
            } => self.for_stmt(init, cond, step, body, *label),
            Stmt::ForIn {
                each,
                expr,
                body,
                label,
                ..
            } => self.for_in_stmt(stmt, *each, expr, body, *label),
            Stmt::Switch {
                scrutinee,
                cases,
                label,
                ..
            } => self.switch_stmt(scrutinee, cases, *label),
            Stmt::Try {
                body,
                catches,
                finally,
            } => self.try_stmt(body, catches, finally.as_deref()),
            Stmt::With { target, body } => self.with_stmt(target, body),
            Stmt::Block(body) => ast::Stmt::new(ast::StmtKind::Block(self.stmts(body))),
            Stmt::Empty => ast::Stmt::new(ast::StmtKind::Empty),
            Stmt::Comment(text) => {
                let comment = if text.starts_with("//") || text.starts_with("/*") {
                    text.to_string()
                } else {
                    format!("//{text}")
                };
                ast::Stmt::new(ast::StmtKind::Comment(comment))
            }
            Stmt::Text(text, semi) => as3_parsed_stmt(text, *semi)
                .unwrap_or_else(|| ast::Stmt::new(ast::StmtKind::Placeholder(text.to_string()))),
            Stmt::ScriptEnd(text) => as3_parsed_stmt(text, true)
                .unwrap_or_else(|| ast::Stmt::new(ast::StmtKind::Placeholder(text.to_string()))),
            Stmt::CapturedDecl { text, semi, .. } => as3_parsed_stmt(text, *semi)
                .unwrap_or_else(|| ast::Stmt::new(ast::StmtKind::Placeholder(text.to_string()))),
            Stmt::Label(text) => ast::Stmt::new(ast::StmtKind::Labeled {
                label: Symbol::intern(text),
                body: Box::new(ast::Stmt::new(ast::StmtKind::Empty)),
            }),
            Stmt::Return(value) => ast::Stmt::new(ast::StmtKind::Return {
                expr: value.as_ref().map(|v| self.expr(v)),
                span: ash_ast::as3::Span::ZERO,
            }),
            Stmt::Throw(value) => ast::Stmt::new(ast::StmtKind::Throw(self.expr(value))),
            Stmt::Break {
                label,
                script_end_return,
                ..
            } => {
                if *script_end_return {
                    ast::Stmt::new(ast::StmtKind::Return {
                        expr: None,
                        span: ash_ast::as3::Span::ZERO,
                    })
                } else {
                    ast::Stmt::new(ast::StmtKind::Break {
                        label: label.map(loop_symbol),
                        span: ash_ast::as3::Span::ZERO,
                    })
                }
            }
            _ => self.declaration_and_goto_stmt(stmt),
        }
    }

    /// Third dispatch group of [`Self::stmt`].
    fn declaration_and_goto_stmt(&self, stmt: &Stmt) -> ast::Stmt {
        match stmt {
            Stmt::Continue { label, .. } => ast::Stmt::new(ast::StmtKind::Continue {
                label: label.map(loop_symbol),
                span: ash_ast::as3::Span::ZERO,
            }),
            Stmt::Goto { label, body } => match (body, label) {
                (Some(body), Some(label)) => ast::Stmt::new(ast::StmtKind::Labeled {
                    label: Symbol::intern(label),
                    body: Box::new(ast::Stmt::new(ast::StmtKind::Block(self.stmts(body)))),
                }),
                (Some(body), None) => ast::Stmt::new(ast::StmtKind::Block(self.stmts(body))),
                (None, label) => ast::Stmt::new(ast::StmtKind::Expr(ast::Expr::spanless(
                    ast::ExprKind::PseudoCall {
                        name: "§§goto".to_string(),
                        args: label
                            .iter()
                            .map(|l| ast::Expr::spanless(ast::ExprKind::Ident(Symbol::intern(l))))
                            .collect(),
                    },
                ))),
            },
            Stmt::As3Import(name) => Self::import_stmt(name),
            Stmt::As3UseNamespace(name) => Self::use_namespace_stmt(name),
            Stmt::As3UsePragma(text) => Self::use_pragma_stmt(stmt, text),
            Stmt::As3Include(path) => ast::Stmt::new(ast::StmtKind::Include(path.to_string())),
            Stmt::As3Class {
                modifiers,
                name,
                extends,
                interfaces,
                members,
                metadata,
                ..
            } => self.class_stmt(
                modifiers,
                name,
                extends.as_deref(),
                interfaces,
                members,
                metadata,
            ),
            Stmt::As3Interface {
                modifiers,
                name,
                supers,
                members,
                metadata,
                ..
            } => self.interface_stmt(stmt, modifiers, name, supers, members, metadata),
            Stmt::As3Method {
                modifiers,
                name,
                kind,
                parameters,
                return_type,
                body,
                metadata,
            } => self.method_stmt(&MethodStmtInputs {
                modifiers,
                name,
                kind: *kind,
                parameters,
                return_type: return_type.as_deref(),
                body: body.as_deref(),
                metadata,
            }),
            Stmt::TraitSlotConst { .. } => self.trait_slot_const_stmt(stmt),
            // Package groupings (As3Package/Package) assemble
            // at program level (the program-lowering entry
            // point of the print-path switch); statement
            // position never legitimately occurs.
            _ => ast::Stmt::new(ast::StmtKind::Empty),
        }
    }
}
