//! HIR visitor trait and walkers.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2/hir/visitor.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: crate-local imports; `DoWhile` walk arm added.

use crate::Program;
use crate::hir::{
    Declaration, Document, Expr, ExprKind, ForCondition, Function, StatementKind, SwitchElement,
};

pub trait MutVisitor {
    fn visit_expr(&mut self, expr: &mut Expr) {
        walk_expr(self, expr);
    }

    fn visit_function(&mut self, function: &mut Function) {
        for statement in &mut function.body {
            walk_statement(self, statement);
        }
    }

    fn visit_statement(&mut self, statement: &mut StatementKind) {
        walk_statement(self, statement);
    }

    fn visit_declaration(&mut self, declaration: &mut Declaration) {
        if let Some(value) = &mut declaration.value {
            self.visit_expr(value);
        }
    }
}

fn walk_for_condition<V: MutVisitor + ?Sized>(visitor: &mut V, condition: &mut ForCondition) {
    match condition {
        ForCondition::Enumerate { object, .. } => visitor.visit_expr(object),
        ForCondition::Classic {
            initialize,
            condition,
            update,
        } => {
            if let Some(initialize) = initialize {
                visitor.visit_statement(initialize);
            }
            for expr in condition {
                visitor.visit_expr(expr);
            }
            for expr in update {
                visitor.visit_expr(expr);
            }
        }
    }
}

fn walk_try_catch<V: MutVisitor + ?Sized>(visitor: &mut V, try_catch: &mut crate::hir::TryCatch) {
    for catch in &mut try_catch.try_body {
        visitor.visit_statement(catch);
    }
    for (_, catch) in &mut try_catch.typed_catches {
        for catch in &mut catch.body {
            visitor.visit_statement(catch);
        }
    }
    if let Some(catch) = &mut try_catch.catch_all {
        for catch in &mut catch.body {
            visitor.visit_statement(catch);
        }
    }
    for statement in &mut try_catch.finally {
        visitor.visit_statement(statement);
    }
}

pub fn walk_statement<V: MutVisitor + ?Sized>(visitor: &mut V, statement: &mut StatementKind) {
    match statement {
        StatementKind::Declare(declaration) => {
            visitor.visit_declaration(declaration);
        }
        StatementKind::Return(exprs) | StatementKind::Throw(exprs) => {
            for expr in exprs {
                visitor.visit_expr(expr);
            }
        }
        StatementKind::Expr(expr) => {
            visitor.visit_expr(expr);
        }
        StatementKind::Block(statements) => {
            for statement in statements {
                visitor.visit_statement(statement);
            }
        }
        StatementKind::ForIn { condition, body } => {
            walk_for_condition(visitor, condition);
            visitor.visit_statement(body);
        }
        StatementKind::While { condition: e, body }
        | StatementKind::TellTarget { target: e, body }
        | StatementKind::With { target: e, body } => {
            visitor.visit_expr(e);
            visitor.visit_statement(body);
        }
        StatementKind::DoWhile { condition, body } => {
            visitor.visit_statement(body);
            visitor.visit_expr(condition);
        }
        StatementKind::If { condition, yes, no } => {
            visitor.visit_expr(condition);
            visitor.visit_statement(yes);
            if let Some(no) = no {
                visitor.visit_statement(no);
            }
        }
        StatementKind::Break | StatementKind::Continue | StatementKind::InlinePCode(_) => {}
        StatementKind::Try(try_catch) => walk_try_catch(visitor, try_catch),
        StatementKind::WaitForFrame {
            frame,
            scene,
            if_loaded,
        } => {
            visitor.visit_expr(frame);
            if let Some(scene) = scene {
                visitor.visit_expr(scene);
            }
            visitor.visit_statement(if_loaded);
        }
        StatementKind::Switch { target, elements } => {
            visitor.visit_expr(target);
            for element in elements {
                match element {
                    SwitchElement::Case(case) => visitor.visit_expr(case),
                    SwitchElement::Default => {}
                    SwitchElement::Statement(stmt) => visitor.visit_statement(stmt),
                }
            }
        }
    }
}

fn walk_start_drag<V: MutVisitor + ?Sized>(visitor: &mut V, value: &mut ExprKind) {
    if let ExprKind::StartDrag {
        target,
        constraints,
        ..
    } = value
    {
        visitor.visit_expr(target);
        if let Some((a, b, c, d)) = constraints {
            visitor.visit_expr(a);
            visitor.visit_expr(b);
            visitor.visit_expr(c);
            visitor.visit_expr(d);
        }
    }
}

fn walk_substring<V: MutVisitor + ?Sized>(visitor: &mut V, value: &mut ExprKind) {
    let (ExprKind::Substring {
        string,
        start,
        length,
    }
    | ExprKind::MBSubstring {
        string,
        start,
        length,
    }) = value
    else {
        return;
    };
    visitor.visit_expr(string);
    visitor.visit_expr(start);
    visitor.visit_expr(length);
}

#[expect(
    clippy::too_many_lines,
    reason = "exhaustive HIR expr walk kept in one match"
)]
pub fn walk_expr<V: MutVisitor + ?Sized>(visitor: &mut V, expr: &mut Expr) {
    match &mut expr.value {
        ExprKind::Call { name, args } | ExprKind::New { name, args } => {
            visitor.visit_expr(name);
            for arg in args {
                visitor.visit_expr(arg);
            }
        }
        ExprKind::DuplicateMovieClip {
            source,
            target,
            depth,
        } => {
            visitor.visit_expr(source);
            visitor.visit_expr(target);
            visitor.visit_expr(depth);
        }
        ExprKind::AsciiToChar(value)
        | ExprKind::MBAsciiToChar(value)
        | ExprKind::CallFrame(value)
        | ExprKind::UnaryOperator(_, value)
        | ExprKind::TypeOf(value)
        | ExprKind::Delete(value)
        | ExprKind::Void(value)
        | ExprKind::GetVariable(value)
        | ExprKind::GotoFrame(value, _)
        | ExprKind::CastToInteger(value)
        | ExprKind::CastToNumber(value)
        | ExprKind::CastToString(value)
        | ExprKind::StringLength(value)
        | ExprKind::MBStringLength(value)
        | ExprKind::CharToAscii(value)
        | ExprKind::MBCharToAscii(value)
        | ExprKind::GetTargetPath(value)
        | ExprKind::Trace(value)
        | ExprKind::RemoveSprite(value)
        | ExprKind::GetRandomNumber(value)
        | ExprKind::GetProperty(value, _) => visitor.visit_expr(value),
        ExprKind::Constant(_)
        | ExprKind::GetTime
        | ExprKind::NextFrame
        | ExprKind::PreviousFrame
        | ExprKind::Play
        | ExprKind::Stop
        | ExprKind::StopSounds
        | ExprKind::EndDrag
        | ExprKind::ToggleQuality => {}
        ExprKind::BinaryOperator(_, left, right) => {
            visitor.visit_expr(left);
            visitor.visit_expr(right);
        }
        ExprKind::Ternary { condition, yes, no } => {
            visitor.visit_expr(condition);
            visitor.visit_expr(yes);
            visitor.visit_expr(no);
        }
        ExprKind::InitObject(values) => {
            for (_key, value) in values {
                visitor.visit_expr(value);
            }
        }
        ExprKind::InitArray(values) => {
            for value in values {
                visitor.visit_expr(value);
            }
        }
        ExprKind::Field(parent, child) => {
            visitor.visit_expr(parent);
            visitor.visit_expr(child);
        }
        ExprKind::NullConditional { base, name } | ExprKind::Descendants { object: base, name } => {
            visitor.visit_expr(base);
            visitor.visit_expr(name);
        }
        ExprKind::ApplyType { object, params } => {
            visitor.visit_expr(object);
            for param in params {
                visitor.visit_expr(param);
            }
        }
        ExprKind::Filter { object, predicate } => {
            visitor.visit_expr(object);
            visitor.visit_expr(predicate);
        }
        ExprKind::Function(function) => {
            visitor.visit_function(function);
        }
        ExprKind::SetVariable(name, value) => {
            visitor.visit_expr(name);
            visitor.visit_expr(value);
        }
        ExprKind::GetUrl { target, url, .. } => {
            visitor.visit_expr(target);
            visitor.visit_expr(url);
        }
        ExprKind::CastToObject { class, object } => {
            visitor.visit_expr(class);
            visitor.visit_expr(object);
        }
        ExprKind::Substring { .. } | ExprKind::MBSubstring { .. } => {
            walk_substring(visitor, &mut expr.value);
        }
        ExprKind::StartDrag { .. } => walk_start_drag(visitor, &mut expr.value),
        ExprKind::SetProperty(obj, _, value) => {
            visitor.visit_expr(obj);
            visitor.visit_expr(value);
        }
    }
}

pub fn walk_document<V: MutVisitor + ?Sized>(visitor: &mut V, document: &mut Document) {
    match document {
        Document::Script { statements, .. } => {
            for statement in statements {
                visitor.visit_statement(statement);
            }
        }
        Document::Interface(_interface) => {}
        Document::Class(class) => {
            for function in class.functions.values_mut() {
                visitor.visit_function(&mut function.function);
            }
            visitor.visit_function(&mut class.constructor);
        }
        Document::Invalid => {}
    }
}

pub fn walk_program<V: MutVisitor + ?Sized>(visitor: &mut V, program: &mut Program) {
    for class in &mut program.classes {
        for method in class.functions.values_mut() {
            visitor.visit_function(&mut method.function);
        }
        visitor.visit_function(&mut class.constructor);
    }
    for statement in &mut program.initial_script {
        visitor.visit_statement(statement);
    }
}
