// SPDX-License-Identifier: LGPL-3.0-or-later
//! Statement lowering dispatch.

use ash_asc_parser::ast::{self as ast};
use ash_ids::Symbol;

use super::Lower;
use super::names;
use crate::ir::temp_walk::temp_decl_header;
use crate::ir::{ExprKind, ExprRef, Stmt};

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
                    // Spliced with the enclosing context for now;
                    // the declaration slice resolves the body's
                    // own naming context.
                    out.extend(self.stmts(&body.body.stmts));
                }
                _ => out.push(self.stmt(stmt)),
            }
        }
        out
    }

    /// Lower one IR statement. Constructs without a structural
    /// mapping yet render through the token printer raw.
    #[expect(
        clippy::too_many_lines,
        reason = "exhaustive Stmt dispatch table kept in one match"
    )]
    pub(crate) fn stmt(&self, stmt: &Stmt) -> ast::Stmt {
        match stmt {
            Stmt::Expr(expr) => self.expr_stmt(stmt, expr),
            Stmt::AssignLocal {
                reg,
                value,
                compound_op,
                compound_value,
                ty,
                hide_value,
                declared,
            } => {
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
                        None => self.raw_stmt(stmt),
                    }
                }
            }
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
                        None => self.raw_stmt(stmt),
                    }
                }
            }
            Stmt::TempDecl { header, value, .. } => self.temp_decl_stmt(stmt, header, Some(value)),
            Stmt::Push { value, as_comment } => {
                if *as_comment {
                    self.raw_stmt(stmt)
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
                        || ast::Expr::spanless(ast::ExprKind::RawText(String::new())),
                        |v| self.expr(v),
                    )),
                }),
            )),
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
                let comment = if text.starts_with("//") {
                    text.to_string()
                } else {
                    format!("//{text}")
                };
                ast::Stmt::new(ast::StmtKind::Comment(comment))
            }
            Stmt::Text(text, _) | Stmt::ScriptEnd(text) | Stmt::CapturedDecl { text, .. } => {
                ast::Stmt::new(ast::StmtKind::RawText(text.to_string()))
            }
            Stmt::Label(text) => ast::Stmt::new(ast::StmtKind::Labeled {
                label: Symbol::intern(text),
                body: Box::new(ast::Stmt::new(ast::StmtKind::Empty)),
            }),
            Stmt::Return(value) => ast::Stmt::new(ast::StmtKind::Return {
                expr: value.as_ref().map(|v| self.expr(v)),
                span: ash_asc_parser::lexer::Span::ZERO,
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
                        span: ash_asc_parser::lexer::Span::ZERO,
                    })
                } else {
                    ast::Stmt::new(ast::StmtKind::Break {
                        label: label.map(loop_symbol),
                        span: ash_asc_parser::lexer::Span::ZERO,
                    })
                }
            }
            Stmt::Continue { label, .. } => ast::Stmt::new(ast::StmtKind::Continue {
                label: label.map(loop_symbol),
                span: ash_asc_parser::lexer::Span::ZERO,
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
            _ => self.raw_stmt(stmt),
        }
    }

    /// Expression statement, lifting declared forms (which the
    /// token printer renders as `var …`) to `Var` statements.
    fn expr_stmt(&self, stmt: &Stmt, expr: &ExprRef) -> ast::Stmt {
        match &expr.kind {
            ExprKind::Local {
                reg,
                declared_ty: Some(dt),
                ..
            } => {
                let name = Symbol::intern(&self.ctx().reg_name(*reg));
                self.var_stmt(name, Some(dt), None)
            }
            ExprKind::Slot {
                display,
                declared_ty: Some(dt),
                ..
            } => self.var_stmt(Symbol::intern(display), Some(dt), None),
            ExprKind::AssignLocal {
                reg,
                value,
                compound_op,
                compound_value,
                ty,
                declared_ty: Some(dt),
                ..
            } => self.declared_local_stmt(
                stmt,
                *reg,
                value.as_ref(),
                compound_op
                    .as_deref()
                    .map(|op| (op, compound_value.as_ref())),
                Some(dt).or(ty.as_ref()),
            ),
            ExprKind::Assign {
                target,
                value,
                compound,
                declared_ty: Some(dt),
                ..
            } => self.declared_assign_stmt(
                stmt,
                target,
                value.as_ref(),
                compound.as_deref().map(|op| (op, value.as_ref())),
                Some(dt),
            ),
            ExprKind::Temp {
                index,
                value,
                set: true,
                declaration: true,
                ..
            } => {
                let header = temp_decl_header(self.ctx().dialect, *index);
                let mut unwrapped: Option<&ExprRef> = value.as_ref();
                while let Some(v) = unwrapped {
                    match &v.kind {
                        ExprKind::Temp {
                            index: idx,
                            value: Some(inner),
                            ..
                        } if *idx == *index => unwrapped = Some(inner),
                        _ => break,
                    }
                }
                self.temp_decl_stmt(stmt, &header, unwrapped)
            }
            _ => ast::Stmt::new(ast::StmtKind::Expr(self.expr(expr))),
        }
    }

    /// Whether `target = value` re-assigns a slot to its own
    /// displayed name (rendered empty by the token printer).
    fn is_self_slot_assign(
        &self,
        target: &ExprRef,
        value: Option<&ExprRef>,
        compound: Option<&str>,
    ) -> bool {
        if compound.is_some() {
            return false;
        }
        let Some(value) = value else {
            return false;
        };
        let ExprKind::Slot { display, .. } = &target.kind else {
            return false;
        };
        self.expr_text(value) == display.as_ref()
    }

    /// `var _temp_N[:ty] = value` from a temp-declaration header.
    fn temp_decl_stmt(&self, stmt: &Stmt, header: &str, value: Option<&ExprRef>) -> ast::Stmt {
        let Some(rest) = header.strip_prefix("var ") else {
            return self.raw_stmt(stmt);
        };
        let rest = rest.strip_suffix(" = ").unwrap_or(rest);
        let (name_text, ty_text) = match rest.split_once(':') {
            Some((name, ty)) => (name, Some(ty)),
            None => (rest, None),
        };
        if name_text.is_empty() {
            return self.raw_stmt(stmt);
        }
        let init = match value {
            Some(v) if !matches!(v.kind, ExprKind::Empty) => Some(self.try_expr(v, "", false)),
            _ => None,
        };
        let binding = ast::VarBinding::new(Symbol::intern(name_text))
            .with_type(ty_text.map(names::type_ref))
            .with_init(init);
        ast::Stmt::new(ast::StmtKind::Var(ast::VarDef::new(false, vec![binding])))
    }
}
