// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tokens for statements.

use genco::quote;

use super::super::ops::BinOp;
use super::super::shape::{self, WrapSide};
use super::super::{Body, ExprKind, ExprRef, Stmt};
use super::printer::Printer;
use super::stmt_flow::loop_name;
use super::syntax::{Syntax, Toks};

fn stmt_is_empty(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Empty => true,
        Stmt::Decl(tokens) => tokens.is_empty(),
        Stmt::Text(text, _) | Stmt::ScriptEnd(text) | Stmt::CapturedDecl { text, .. } => {
            text.is_empty()
        }
        Stmt::Expr(expr) => matches!(expr.kind, ExprKind::Empty),
        _ => false,
    }
}

/// Whether the statement ends with a `;` (Java `needsSemicolon`).
#[must_use]
pub fn needs_semicolon(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Expr(expr) => !matches!(
            expr.kind,
            ExprKind::As2Function { .. }
                | ExprKind::As2Class { .. }
                | ExprKind::As2Interface { .. }
                | ExprKind::As2StrictMode { .. }
        ),
        Stmt::AssignLocal { .. }
        | Stmt::Assign { .. }
        | Stmt::TempDecl { .. }
        | Stmt::TempAssign { .. }
        | Stmt::Return(_)
        | Stmt::Throw(_)
        | Stmt::Break { .. }
        | Stmt::Continue { .. }
        | Stmt::Push { .. }
        | Stmt::Pop(_, _)
        | Stmt::DoWhile { .. }
        | Stmt::Block(_) => true,
        Stmt::If { .. }
        | Stmt::While { .. }
        | Stmt::UniversalLoop { .. }
        | Stmt::For { .. }
        | Stmt::ForIn { .. }
        | Stmt::Switch { .. }
        | Stmt::Try { .. }
        | Stmt::With { .. }
        | Stmt::As2ForIn { .. }
        | Stmt::As2IfFrameLoaded { .. }
        | Stmt::As2TellTarget { .. }
        | Stmt::Label(_)
        | Stmt::Comment(_)
        | Stmt::Decl(_)
        | Stmt::TraitSlotConst { .. }
        | Stmt::Package { .. }
        | Stmt::ScriptEnd(_)
        | Stmt::Empty => false,
        Stmt::Text(_, semi) | Stmt::CapturedDecl { semi, .. } => *semi,
        Stmt::Goto { body, .. } => body.is_none(),
    }
}

impl<S: Syntax> Printer<'_, S> {
    /// The printable statements of a list, in order.
    #[must_use]
    pub fn commands(&self, stmts: &[Stmt]) -> Toks<S> {
        let items: Vec<Toks<S>> = stmts
            .iter()
            .filter(|stmt| !stmt_is_empty(stmt))
            .map(|stmt| self.stmt(stmt))
            .collect();
        S::sequence(&items)
    }

    /// Tokens of a whole converted method body.
    #[must_use]
    pub fn body(&self, body: &Body) -> Toks<S> {
        self.commands(&body.stmts)
    }

    /// A `{ ... }` block of statements.
    #[must_use]
    pub fn block(&self, stmts: &[Stmt]) -> Toks<S> {
        S::block(&self.commands(stmts))
    }

    fn value_or_empty(&self, value: Option<&ExprRef>) -> Toks<S> {
        value.map_or_else(Toks::new, |v| self.expr(v))
    }

    fn for_in(&self, each: bool, expr: &ExprRef, body: &Toks<S>) -> Toks<S> {
        let ExprKind::Binary {
            op: BinOp::In,
            left,
            right,
            ..
        } = &expr.kind
        else {
            return quote!(for ($(self.expr(expr))) $(S::block(body)));
        };
        let prec = shape::binop_prec(BinOp::In);
        let binding = Self::group_if(shape::wraps(left, prec, WrapSide::Left), self.expr(left));
        let collection =
            Self::group_if(shape::wraps(right, prec, WrapSide::Right), self.expr(right));
        S::for_in(&binding, &collection, each, body)
    }

    /// Whether `target = value` just re-assigns a slot to its own
    /// displayed name (printed as an empty statement).
    fn is_self_slot_assign(&self, stmt: &Stmt) -> bool {
        let Stmt::Assign {
            target,
            value: Some(value),
            compound: None,
            ..
        } = stmt
        else {
            return false;
        };
        let ExprKind::Slot { display, .. } = &target.kind else {
            return false;
        };
        self.expr(value)
            .to_string()
            .is_ok_and(|rendered| rendered == display.as_ref())
    }

    /// Assignment and temp statements.
    fn assign_stmt(&self, stmt: &Stmt) -> Toks<S> {
        let tokens = match stmt {
            Stmt::AssignLocal {
                reg,
                value,
                compound_op,
                compound_value,
                ty,
                hide_value,
                declared,
            } => self.assign_local(
                *reg,
                value.as_ref(),
                compound_op
                    .as_deref()
                    .map(|op| (op, compound_value.as_ref())),
                ty.as_ref(),
                *hide_value,
                *declared,
            ),
            Stmt::Assign {
                target,
                value,
                compound,
                ty,
                declared: true,
                ..
            } => self.declared_assign(
                target,
                value.as_ref(),
                compound.as_ref().map(|op| (op.as_ref(), value.as_ref())),
                ty.as_ref(),
            ),
            Stmt::Assign {
                target,
                value,
                compound,
                ty,
                ..
            } if !self.is_self_slot_assign(stmt) => {
                let tail = self.assign_tail(value.as_ref(), compound.as_deref(), ty.as_ref());
                quote!($(self.expr(target))$tail)
            }
            Stmt::TempDecl { header, value, .. } => {
                let header: &str = header;
                quote!($header$(self.try_expr(value, "", false)))
            }
            Stmt::TempAssign { index, value } => {
                quote!(_temp_$(*index) = $(self.value_or_empty(value.as_ref())))
            }
            _ => Toks::new(),
        };
        S::expr_stmt(&tokens)
    }

    /// Loop statements (with their optional pre-assigned label).
    fn loop_stmt(&self, stmt: &Stmt) -> Toks<S> {
        match stmt {
            Stmt::While {
                cond, body, label, ..
            }
            | Stmt::UniversalLoop {
                cond, body, label, ..
            } => Self::labeled(
                *label,
                S::while_(&self.cond_list(cond), &self.commands(body)),
            ),
            Stmt::DoWhile {
                body, cond, label, ..
            } => Self::labeled(
                *label,
                S::do_while(&self.commands(body), &self.cond_list(cond)),
            ),
            Stmt::For {
                init,
                cond,
                step,
                body,
                label,
                ..
            } => Self::labeled(
                *label,
                S::for_(
                    &self.expr_list(init, ","),
                    &self.bool_expr(cond),
                    &self.expr_list(step, ","),
                    &self.commands(body),
                ),
            ),
            Stmt::ForIn {
                each,
                expr,
                body,
                label,
                ..
            } => Self::labeled(*label, self.for_in(*each, expr, &self.commands(body))),
            _ => Toks::new(),
        }
    }

    /// `goto`/`push`/`pop` statements (pseudo-calls with no AS form).
    fn stack_stmt(&self, stmt: &Stmt) -> Toks<S> {
        match stmt {
            Stmt::Goto { label, body } => match (body, label) {
                (Some(body), Some(label)) => quote!($(&**label):$(self.commands(body))),
                (Some(body), None) => self.commands(body),
                (None, label) => {
                    let args: Vec<Toks<S>> = label.iter().map(|l| quote!($(&**l))).collect();
                    S::expr_stmt(&Self::pseudo_call("§§goto", &args))
                }
            },
            Stmt::Push { value, as_comment } => {
                let value_t = value.as_ref().map(|v| self.try_expr(v, "", false));
                let tokens = if *as_comment {
                    value_t.unwrap_or_default()
                } else {
                    Self::pseudo_call("§§push", &value_t.into_iter().collect::<Vec<_>>())
                };
                S::expr_stmt(&tokens)
            }
            Stmt::Pop(resolved, _) => S::expr_stmt(&self.pop(resolved.as_ref())),
            _ => Toks::new(),
        }
    }

    /// Tokens of one statement, including its `;` where needed.
    #[must_use]
    pub fn stmt(&self, stmt: &Stmt) -> Toks<S> {
        match stmt {
            Stmt::Expr(expr) if needs_semicolon(stmt) => S::expr_stmt(&self.expr(expr)),
            Stmt::Expr(expr) => self.expr(expr),
            Stmt::AssignLocal { .. }
            | Stmt::Assign { .. }
            | Stmt::TempDecl { .. }
            | Stmt::TempAssign { .. } => self.assign_stmt(stmt),
            Stmt::If {
                cond, then_, els, ..
            } => self.if_stmt(cond, then_, els),
            Stmt::While { .. }
            | Stmt::UniversalLoop { .. }
            | Stmt::DoWhile { .. }
            | Stmt::For { .. }
            | Stmt::ForIn { .. } => self.loop_stmt(stmt),
            Stmt::Switch {
                scrutinee,
                cases,
                label,
                ..
            } => self.switch_stmt(scrutinee, cases, *label),
            Stmt::Try { .. } => self.try_stmt(stmt),
            Stmt::With { target, body } => S::with(&self.expr(target), &self.commands(body)),
            Stmt::Return(value) => S::return_(value.as_ref().map(|v| self.expr(v)).as_ref()),
            Stmt::Throw(value) => S::throw(&self.expr(value)),
            Stmt::Break {
                script_end_return: true,
                ..
            } => S::return_(None),
            Stmt::Break { label, .. } => S::break_(label.map(loop_name).as_deref()),
            Stmt::Continue { label, .. } => S::continue_(label.map(loop_name).as_deref()),
            Stmt::Label(text) => quote!($(&**text):),
            Stmt::Block(stmts) => quote!($(self.block(stmts));),
            Stmt::Decl(tokens) => S::decl(self, tokens),
            Stmt::TraitSlotConst {
                trait_,
                value,
                is_static,
                script_index,
                class_index,
                initializer,
                method_index,
                ..
            } => {
                let tokens = if let Some(abc) = &self.ctx.abc {
                    let empty_index;
                    let indexing = if let Some(index) = &self.ctx.abc_index {
                        index.as_ref()
                    } else {
                        empty_index =
                            crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing::new(
                            );
                        &empty_index
                    };
                    crate::flash::abc::types::traits::trait_convert::decl_tokens::items::slot_const_stmt_tokens(
                        abc,
                        indexing,
                        trait_,
                        value.as_ref(),
                        *is_static,
                        *class_index,
                        *script_index,
                        *initializer,
                        *method_index,
                        self.ctx.swf_version,
                        &self.ctx.fully_qualified_names,
                    )
                } else {
                    genco_as3::Tokens::new()
                };
                S::decl(self, &tokens)
            }
            Stmt::Package { name, body } => {
                let as3 = Printer::<genco_as3::As3>::new(self.ctx);
                let body_tokens = as3.commands(body);
                let tokens = genco_as3::helpers::PackageItem::tokens(name, &[], &body_tokens);
                S::decl(self, &tokens)
            }
            Stmt::Empty => Toks::new(),
            Stmt::Comment(text) => S::comment(text),
            Stmt::Text(text, semi) | Stmt::CapturedDecl { text, semi, .. } => {
                if *semi {
                    quote!($(&**text);)
                } else {
                    quote!($(&**text))
                }
            }
            Stmt::ScriptEnd(text) => quote!($(&**text)),
            Stmt::Goto { .. } | Stmt::Push { .. } | Stmt::Pop(_, _) => self.stack_stmt(stmt),
            Stmt::As2ForIn { .. } | Stmt::As2IfFrameLoaded { .. } | Stmt::As2TellTarget { .. } => {
                S::extension_stmt(self, stmt)
            }
        }
    }
}
