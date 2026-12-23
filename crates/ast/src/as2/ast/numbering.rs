//! Post-parse node numbering: assign per-file [`NodeId`]s in
//! deterministic parse (source) order.
//!
//! Ids are assigned by this whole-document walk after parsing,
//! never inside the parser combinators: speculative/backtracking
//! parses must not burn ids nondeterministically. Numbering starts
//! at 1, so `NodeId(0)` ([`UNNUMBERED_NODE`]) marks hand-built
//! nodes. Statements, expressions, declarations, class members and
//! interface signatures (the `Spanned` node wrappers) are numbered;
//! bare name tokens (`Spanned<String>` fields) stay unnumbered.

use super::{
    Catch, ClassMember, Declaration, Document, Expr, ExprKind, ForCondition, Function, Statement,
    StatementKind, SwitchElement, TryCatch,
};
use crate::as2::ast::trivia::UNNUMBERED_NODE;
use crate::as2::span::Spanned;
use ash_ids::NodeId;

/// Assign every node in `document` its per-file id, in source
/// (pre-order) order. Idempotent on an already-numbered tree.
pub fn number_nodes(document: &mut Document) {
    let mut numberer = Numberer { next: 1 };
    numberer.document(document);
}

struct Numberer {
    next: u32,
}

impl Numberer {
    fn assign(&mut self) -> NodeId {
        let id = NodeId::new(self.next);
        self.next = self.next.wrapping_add(1);
        id
    }

    fn document(&mut self, document: &mut Document) {
        for statement in &mut document.statements {
            self.statement(statement);
        }
    }

    fn statements(&mut self, statements: &mut [Statement]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    fn exprs(&mut self, exprs: &mut [Expr]) {
        for expr in exprs {
            self.expr(expr);
        }
    }

    fn declaration(&mut self, declaration: &mut Spanned<Declaration>) {
        declaration.id = self.assign();
        if let Some(value) = &mut declaration.value.value {
            self.expr(value);
        }
    }

    fn function(&mut self, function: &mut Function) {
        self.statements(&mut function.body);
    }

    fn catch(&mut self, catch: &mut Catch) {
        self.statements(&mut catch.body);
    }

    fn try_catch(&mut self, try_catch: &mut TryCatch) {
        self.statements(&mut try_catch.try_body);
        for (_, catch) in &mut try_catch.typed_catches {
            self.catch(catch);
        }
        if let Some(catch) = &mut try_catch.catch_all {
            self.catch(catch);
        }
        self.statements(&mut try_catch.finally);
    }

    fn for_condition(&mut self, condition: &mut ForCondition) {
        match condition {
            ForCondition::Enumerate { object, .. } => self.expr(object),
            ForCondition::Classic {
                initialize,
                condition,
                update,
            } => {
                if let Some(init) = initialize {
                    self.statement(init);
                }
                self.exprs(condition);
                self.exprs(update);
            }
        }
    }

    fn switch_element(&mut self, element: &mut SwitchElement) {
        match element {
            SwitchElement::Case(expr) => self.expr(expr),
            SwitchElement::Statement(stmt) => self.statement(stmt),
            SwitchElement::Default => {}
        }
    }

    fn class_member(&mut self, member: &mut Spanned<ClassMember>) {
        member.id = self.assign();
        match &mut member.value {
            ClassMember::Function(function) => self.function(function),
            ClassMember::Variable(decl) => {
                if let Some(value) = &mut decl.value {
                    self.expr(value);
                }
            }
        }
    }

    fn statement(&mut self, statement: &mut Statement) {
        statement.id = self.assign();
        match &mut statement.value {
            StatementKind::Declare(decls) => {
                for decl in decls {
                    self.declaration(decl);
                }
            }
            StatementKind::Return(values) | StatementKind::Throw(values) => {
                self.exprs(values);
            }
            StatementKind::Expr(expr) => self.expr(expr),
            StatementKind::Block(stmts) => self.statements(stmts),
            StatementKind::ForIn { condition, body } => {
                self.for_condition(condition);
                self.statement(body);
            }
            StatementKind::While { condition, body }
            | StatementKind::DoWhile { condition, body }
            | StatementKind::With {
                target: condition,
                body,
            } => {
                self.expr(condition);
                self.statement(body);
            }
            StatementKind::If { condition, yes, no } => {
                self.expr(condition);
                self.statement(yes);
                if let Some(no) = no {
                    self.statement(no);
                }
            }
            StatementKind::Try(try_catch) => self.try_catch(try_catch),
            StatementKind::WaitForFrame {
                frame,
                scene,
                if_loaded,
            } => {
                self.expr(frame);
                if let Some(scene) = scene {
                    self.expr(scene);
                }
                self.statement(if_loaded);
            }
            StatementKind::TellTarget { target, body } => {
                self.expr(target);
                self.statement(body);
            }
            StatementKind::Switch { target, elements } => {
                self.expr(target);
                for element in elements {
                    self.switch_element(element);
                }
            }
            StatementKind::Interface { body, .. } => {
                for signature in body {
                    signature.id = self.assign();
                }
            }
            StatementKind::Class { members, .. }
            | StatementKind::IntrinsicClass { members, .. } => {
                for (member, _attrs) in members {
                    self.class_member(member);
                }
            }
            StatementKind::TimelineHandler { body, .. } | StatementKind::Labeled { body, .. } => {
                self.statement(body);
            }
            StatementKind::Break(_)
            | StatementKind::Continue(_)
            | StatementKind::InlinePCode(_)
            | StatementKind::Import(_)
            | StatementKind::Include(_)
            | StatementKind::Error
            | StatementKind::StrictMode
            | StatementKind::RawText(_)
            | StatementKind::Placeholder(_)
            | StatementKind::Comment(_) => {}
        }
    }

    fn expr(&mut self, expr: &mut Expr) {
        expr.id = self.assign();
        match &mut expr.value {
            ExprKind::Constant(_) | ExprKind::RawText(_) | ExprKind::Placeholder(_) => {}
            ExprKind::Call { name, args } | ExprKind::New { name, args } => {
                self.expr(name);
                self.exprs(args);
            }
            ExprKind::BinaryOperator(_, left, right) => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::UnaryOperator(_, value)
            | ExprKind::Parenthesis(value)
            | ExprKind::TypeOf(value)
            | ExprKind::Delete(value)
            | ExprKind::Void(value)
            | ExprKind::GetVariable(value) => self.expr(value),
            ExprKind::Ternary { condition, yes, no } => {
                self.expr(condition);
                self.expr(yes);
                self.expr(no);
            }
            ExprKind::InitObject(values) => {
                for (key, value) in values {
                    if let super::ObjectKey::Computed(key_expr) = key {
                        self.expr(key_expr);
                    }
                    self.expr(value);
                }
            }
            ExprKind::Comma(values) | ExprKind::InitArray(values) => self.exprs(values),
            ExprKind::Declare(decl) => self.declaration(decl),
            ExprKind::Field(object, field) => {
                self.expr(object);
                self.expr(field);
            }
            ExprKind::NullConditional { base, name } => {
                self.expr(base);
                self.expr(name);
            }
            ExprKind::ApplyType { object, params } => {
                self.expr(object);
                self.exprs(params);
            }
            ExprKind::Descendants { object, name }
            | ExprKind::Filter {
                object,
                predicate: name,
            } => {
                self.expr(object);
                self.expr(name);
            }
            ExprKind::Function(function) => self.function(function),
            ExprKind::SetVariable(name, value) => {
                self.expr(name);
                self.expr(value);
            }
            ExprKind::PseudoCall { args, .. } => self.exprs(args),
        }
    }
}

/// `true` for nodes a numbering pass has reached (see module docs).
#[must_use]
pub fn is_numbered(id: NodeId) -> bool {
    id != UNNUMBERED_NODE
}
