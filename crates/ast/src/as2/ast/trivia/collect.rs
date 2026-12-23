//! Read-only AST walk gathering `(NodeId, Span)` pairs for
//! span-matching trivia onto numbered nodes (mirror of
//! `ast::numbering`).

use super::NodeId;
use crate::as2::ast::ObjectKey;
use crate::as2::ast::{
    Catch, ClassMember, Declaration, Document, Expr, ExprKind, ForCondition, Statement,
    StatementKind, SwitchElement,
};
use crate::as2::span::{Span, Spanned};

type Pair = (NodeId, Span);

pub(super) fn collect_document(document: &Document, out: &mut Vec<Pair>) {
    for statement in &document.statements {
        collect_statement(statement, out);
    }
}

fn collect_statements(statements: &[Statement], out: &mut Vec<Pair>) {
    for statement in statements {
        collect_statement(statement, out);
    }
}

fn collect_exprs(exprs: &[Expr], out: &mut Vec<Pair>) {
    for expr in exprs {
        collect_expr(expr, out);
    }
}

fn collect_declaration(decl: &Spanned<Declaration>, out: &mut Vec<Pair>) {
    out.push((decl.id, decl.span));
    if let Some(value) = &decl.value.value {
        collect_expr(value, out);
    }
}

fn collect_catch(catch: &Catch, out: &mut Vec<Pair>) {
    collect_statements(&catch.body, out);
}

fn collect_for_condition(condition: &ForCondition, out: &mut Vec<Pair>) {
    match condition {
        ForCondition::Enumerate { object, .. } => collect_expr(object, out),
        ForCondition::Classic {
            initialize,
            condition,
            update,
        } => {
            if let Some(init) = initialize {
                collect_statement(init, out);
            }
            collect_exprs(condition, out);
            collect_exprs(update, out);
        }
    }
}

fn collect_switch(elements: &[SwitchElement], out: &mut Vec<Pair>) {
    for element in elements {
        match element {
            SwitchElement::Case(expr) => collect_expr(expr, out),
            SwitchElement::Statement(stmt) => collect_statement(stmt, out),
            SwitchElement::Default => {}
        }
    }
}

fn collect_class_member(member: &Spanned<ClassMember>, out: &mut Vec<Pair>) {
    match &member.value {
        ClassMember::Function(function) => collect_statements(&function.body, out),
        ClassMember::Variable(decl) => {
            if let Some(value) = &decl.value {
                collect_expr(value, out);
            }
        }
    }
}

fn collect_statement(statement: &Statement, out: &mut Vec<Pair>) {
    out.push((statement.id, statement.span));
    match &statement.value {
        StatementKind::Declare(decls) => {
            for decl in decls {
                collect_declaration(decl, out);
            }
        }
        StatementKind::Return(values) | StatementKind::Throw(values) => {
            collect_exprs(values, out);
        }
        StatementKind::Expr(expr) => collect_expr(expr, out),
        StatementKind::Block(stmts) => collect_statements(stmts, out),
        StatementKind::ForIn { condition, body } => {
            collect_for_condition(condition, out);
            collect_statement(body, out);
        }
        StatementKind::While { condition, body }
        | StatementKind::DoWhile { condition, body }
        | StatementKind::With {
            target: condition,
            body,
        } => {
            collect_expr(condition, out);
            collect_statement(body, out);
        }
        StatementKind::If { condition, yes, no } => {
            collect_expr(condition, out);
            collect_statement(yes, out);
            if let Some(no) = no {
                collect_statement(no, out);
            }
        }
        StatementKind::Try(try_catch) => {
            collect_statements(&try_catch.try_body, out);
            for (_, catch) in &try_catch.typed_catches {
                collect_catch(catch, out);
            }
            if let Some(catch) = &try_catch.catch_all {
                collect_catch(catch, out);
            }
            collect_statements(&try_catch.finally, out);
        }
        StatementKind::WaitForFrame {
            frame,
            scene,
            if_loaded,
        } => {
            collect_expr(frame, out);
            if let Some(scene) = scene {
                collect_expr(scene, out);
            }
            collect_statement(if_loaded, out);
        }
        StatementKind::TellTarget { target, body } => {
            collect_expr(target, out);
            collect_statement(body, out);
        }
        StatementKind::Switch { target, elements } => {
            collect_expr(target, out);
            collect_switch(elements, out);
        }
        StatementKind::Interface { body, .. } => {
            for signature in body {
                out.push((signature.id, signature.span));
            }
        }
        StatementKind::Class { members, .. } | StatementKind::IntrinsicClass { members, .. } => {
            for (member, _attrs) in members {
                out.push((member.id, member.span));
                collect_class_member(member, out);
            }
        }
        StatementKind::TimelineHandler { body, .. } | StatementKind::Labeled { body, .. } => {
            collect_statement(body, out);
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

fn collect_expr(expr: &Expr, out: &mut Vec<Pair>) {
    out.push((expr.id, expr.span));
    match &expr.value {
        ExprKind::Constant(_) | ExprKind::RawText(_) | ExprKind::Placeholder(_) => {}
        ExprKind::Call { name, args } | ExprKind::New { name, args } => {
            collect_expr(name, out);
            collect_exprs(args, out);
        }
        ExprKind::BinaryOperator(_, left, right) => {
            collect_expr(left, out);
            collect_expr(right, out);
        }
        ExprKind::UnaryOperator(_, value)
        | ExprKind::Parenthesis(value)
        | ExprKind::TypeOf(value)
        | ExprKind::Delete(value)
        | ExprKind::Void(value)
        | ExprKind::GetVariable(value) => collect_expr(value, out),
        ExprKind::Ternary { condition, yes, no } => {
            collect_expr(condition, out);
            collect_expr(yes, out);
            collect_expr(no, out);
        }
        ExprKind::InitObject(values) => {
            for (key, value) in values {
                if let ObjectKey::Computed(key_expr) = key {
                    collect_expr(key_expr, out);
                }
                collect_expr(value, out);
            }
        }
        ExprKind::Comma(values) | ExprKind::InitArray(values) => collect_exprs(values, out),
        ExprKind::Declare(decl) => collect_declaration(decl, out),
        ExprKind::Field(object, field) => {
            collect_expr(object, out);
            collect_expr(field, out);
        }
        ExprKind::NullConditional { base, name } => {
            collect_expr(base, out);
            collect_expr(name, out);
        }
        ExprKind::ApplyType { object, params } => {
            collect_expr(object, out);
            collect_exprs(params, out);
        }
        ExprKind::Descendants { object, name }
        | ExprKind::Filter {
            object,
            predicate: name,
        } => {
            collect_expr(object, out);
            collect_expr(name, out);
        }
        ExprKind::Function(function) => collect_statements(&function.body, out),
        ExprKind::SetVariable(name, value) => {
            collect_expr(name, out);
            collect_expr(value, out);
        }
        ExprKind::PseudoCall { args, .. } => collect_exprs(args, out),
    }
}
