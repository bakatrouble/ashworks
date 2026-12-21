//! Shared test helpers: parse-with-trivia via the `ash-as2`
//! lexer/parser APIs, plus the round-trip check
//! `parse(print(ast)) == ast` modulo spans/ids (equality already
//! ignores ids; spans are zeroed by the walk below — `Document`
//! has neither `Clone` nor `PartialEq`, so the check compares
//! the statement lists in place) and idempotence
//! `print(parse(print(x))) == print(x)`.

use ash_as2::ast::{
    ClassMember, Declaration, Document, Expr, ForCondition, Function, Statement, StatementKind,
    SwitchElement, TriviaTable,
};
use ash_as2::span::{Span, Spanned};
use ash_as2::{FileId, Lexer};
use ash_print::as2::{PrintOptions, print_document_with_trivia};

/// Parse `src` (BOM stripped consistently) and build its
/// trivia side table over the same tokens. The table is built
/// over the token stream with `Newline` tokens excluded: the
/// grammar skips newlines everywhere, and including them would
/// split every gap at line boundaries (whitespace segments
/// would never contain a newline, and comments on their own
/// lines would land in the gap before a newline token, which
/// `collect` assigns to no node).
pub fn parse_with_trivia(src: &str) -> Result<(Document, TriviaTable), String> {
    let stripped = ash_as2::lexer::strip_bom(src);
    let file_id = FileId::new(0);
    let tokens = Lexer::new(stripped, file_id).into_vec();
    let document = ash_as2::parse_tokens(stripped, &tokens, file_id, None)
        .map_err(|diags| format!("{diags:?}"))?;
    let content_tokens: Vec<_> = tokens
        .iter()
        .filter(|token| token.kind != ash_as2::TokenKind::Newline)
        .copied()
        .collect();
    let gaps = ash_as2::ast::gaps_for(stripped, &content_tokens);
    let trivia = TriviaTable::collect(&document, &gaps, &content_tokens);
    Ok((document, trivia))
}

fn zero_span(span: &mut Span) {
    *span = Span::default();
}

fn zero_opt<T>(spanned: &mut Option<Spanned<T>>) {
    if let Some(spanned) = spanned {
        zero_span(&mut spanned.span);
    }
}

fn zero_signature(signature: &mut ash_as2::ast::FunctionSignature) {
    zero_opt(&mut signature.name);
    signature
        .args
        .iter_mut()
        .for_each(|arg| zero_opt(&mut arg.type_name));
    zero_opt(&mut signature.return_type);
}

fn zero_function(function: &mut Function) {
    zero_signature(&mut function.signature);
    function.body.iter_mut().for_each(zero_stmt);
}

fn zero_decl_fields(decl: &mut Declaration) {
    zero_span(&mut decl.name.span);
    zero_opt(&mut decl.type_name);
    decl.value.iter_mut().for_each(zero_expr);
}

fn zero_expr(expr: &mut Expr) {
    zero_span(&mut expr.span);
    match &mut expr.value {
        ash_as2::ast::ExprKind::Call { name, args }
        | ash_as2::ast::ExprKind::New { name, args } => {
            zero_expr(name);
            for arg in args {
                zero_expr(arg);
            }
        }
        ash_as2::ast::ExprKind::BinaryOperator(_, left, right) => {
            zero_expr(left);
            zero_expr(right);
        }
        ash_as2::ast::ExprKind::UnaryOperator(_, inner)
        | ash_as2::ast::ExprKind::Parenthesis(inner)
        | ash_as2::ast::ExprKind::TypeOf(inner)
        | ash_as2::ast::ExprKind::Delete(inner)
        | ash_as2::ast::ExprKind::Void(inner)
        | ash_as2::ast::ExprKind::GetVariable(inner) => zero_expr(inner),
        ash_as2::ast::ExprKind::Ternary { condition, yes, no } => {
            zero_expr(condition);
            zero_expr(yes);
            zero_expr(no);
        }
        ash_as2::ast::ExprKind::InitObject(values) => {
            for (key, value) in values {
                match key {
                    ash_as2::ast::ObjectKey::Name(_) => {}
                    ash_as2::ast::ObjectKey::Computed(key_expr) => zero_expr(key_expr),
                }
                zero_expr(value);
            }
        }
        ash_as2::ast::ExprKind::Comma(values) | ash_as2::ast::ExprKind::InitArray(values) => {
            values.iter_mut().for_each(zero_expr);
        }
        ash_as2::ast::ExprKind::Declare(decl) => {
            zero_span(&mut decl.span);
            zero_decl_fields(&mut decl.value);
        }
        ash_as2::ast::ExprKind::Field(object, field) => {
            zero_expr(object);
            zero_expr(field);
        }
        ash_as2::ast::ExprKind::NullConditional { base, name } => {
            zero_expr(base);
            zero_expr(name);
        }
        ash_as2::ast::ExprKind::ApplyType { object, params } => {
            zero_expr(object);
            params.iter_mut().for_each(zero_expr);
        }
        ash_as2::ast::ExprKind::Descendants { object, name } => {
            zero_expr(object);
            zero_expr(name);
        }
        ash_as2::ast::ExprKind::Filter { object, predicate } => {
            zero_expr(object);
            zero_expr(predicate);
        }
        ash_as2::ast::ExprKind::Function(function) => zero_function(function),
        ash_as2::ast::ExprKind::SetVariable(name, value) => {
            zero_expr(name);
            zero_expr(value);
        }
        ash_as2::ast::ExprKind::PseudoCall { args, .. } => {
            args.iter_mut().for_each(zero_expr);
        }
        ash_as2::ast::ExprKind::Constant(_) | ash_as2::ast::ExprKind::RawText(_) => {}
    }
}

fn zero_stmts(stmts: &mut [Statement]) {
    for stmt in stmts {
        zero_stmt(stmt);
    }
}

fn zero_catch(catch: &mut ash_as2::ast::Catch) {
    zero_span(&mut catch.name.span);
    zero_stmts(&mut catch.body);
}

fn zero_stmt(stmt: &mut Statement) {
    zero_span(&mut stmt.span);
    match &mut stmt.value {
        StatementKind::Declare(decls) => {
            for decl in decls {
                zero_span(&mut decl.span);
                zero_decl_fields(&mut decl.value);
            }
        }
        StatementKind::Return(values) | StatementKind::Throw(values) => {
            for value in values {
                zero_expr(value);
            }
        }
        StatementKind::Expr(expr) => zero_expr(expr),
        StatementKind::Block(stmts) => zero_stmts(stmts),
        StatementKind::ForIn { condition, body } => {
            zero_for_condition(condition);
            zero_stmt(body);
        }
        StatementKind::While { condition, body }
        | StatementKind::DoWhile { condition, body }
        | StatementKind::With {
            target: condition,
            body,
        } => {
            zero_expr(condition);
            zero_stmt(body);
        }
        StatementKind::If { condition, yes, no } => {
            zero_expr(condition);
            zero_stmt(yes);
            if let Some(no) = no {
                zero_stmt(no);
            }
        }
        StatementKind::Try(try_catch) => zero_try_catch(try_catch),
        StatementKind::WaitForFrame {
            frame,
            scene,
            if_loaded,
        } => {
            zero_expr(frame);
            if let Some(scene) = scene {
                zero_expr(scene);
            }
            zero_stmt(if_loaded);
        }
        StatementKind::TellTarget { target, body } => {
            zero_expr(target);
            zero_stmt(body);
        }
        StatementKind::Switch { target, elements } => {
            zero_expr(target);
            for element in elements {
                match element {
                    SwitchElement::Case(expr) => zero_expr(expr),
                    SwitchElement::Statement(inner) => zero_stmt(inner),
                    SwitchElement::Default => {}
                }
            }
        }
        StatementKind::Interface {
            name,
            extends,
            body,
        } => zero_interface(name, extends, body),
        StatementKind::Class {
            name,
            extends,
            implements,
            members,
        }
        | StatementKind::IntrinsicClass {
            name,
            extends,
            implements,
            members,
        } => zero_class(name, extends, implements, members),
        StatementKind::TimelineHandler { event, body, .. } => {
            zero_span(&mut event.span);
            zero_stmt(body);
        }
        StatementKind::Labeled { body, .. } => zero_stmt(body),
        StatementKind::Break(_)
        | StatementKind::Continue(_)
        | StatementKind::Import(_)
        | StatementKind::Include(_)
        | StatementKind::InlinePCode(_)
        | StatementKind::Error
        | StatementKind::StrictMode
        | StatementKind::RawText(_) => {}
    }
}

fn zero_for_condition(condition: &mut ForCondition) {
    match condition {
        ForCondition::Enumerate { object, .. } => zero_expr(object),
        ForCondition::Classic {
            initialize,
            condition,
            update,
        } => {
            if let Some(init) = initialize {
                zero_stmt(init);
            }
            for expr in condition.iter_mut().chain(update.iter_mut()) {
                zero_expr(expr);
            }
        }
    }
}

fn zero_try_catch(try_catch: &mut ash_as2::ast::TryCatch) {
    zero_stmts(&mut try_catch.try_body);
    for (ty, catch) in &mut try_catch.typed_catches {
        zero_span(&mut ty.span);
        zero_catch(catch);
    }
    if let Some(catch) = &mut try_catch.catch_all {
        zero_catch(catch);
    }
    zero_stmts(&mut try_catch.finally);
}

fn zero_interface(
    name: &mut Spanned<String>,
    extends: &mut Option<Spanned<String>>,
    body: &mut [Spanned<ash_as2::ast::FunctionSignature>],
) {
    zero_span(&mut name.span);
    zero_opt(extends);
    for signature in body {
        zero_span(&mut signature.span);
        zero_signature(&mut signature.value);
    }
}

fn zero_class(
    name: &mut Spanned<String>,
    extends: &mut Option<Spanned<String>>,
    implements: &mut [Spanned<String>],
    members: &mut [(
        Spanned<ClassMember>,
        std::collections::HashMap<ash_as2::ast::ClassMemberAttribute, Span>,
    )],
) {
    zero_span(&mut name.span);
    zero_opt(extends);
    for implement in implements {
        zero_span(&mut implement.span);
    }
    for (member, attrs) in members {
        zero_span(&mut member.span);
        for span in attrs.values_mut() {
            zero_span(span);
        }
        match &mut member.value {
            ClassMember::Function(function) => zero_function(function),
            ClassMember::Variable(decl) => zero_decl_fields(decl),
        }
    }
}

/// Zero every span in the document (ids already compare equal
/// by `Spanned` `PartialEq`).
pub fn zero_spans(document: &mut Document) {
    zero_stmts(&mut document.statements);
}

fn debug_diff(left: &str, right: &str) -> String {
    let at = left
        .bytes()
        .zip(right.bytes())
        .position(|(a, b)| a != b)
        .unwrap_or(left.len().min(right.len()));
    let lo = at.saturating_sub(200);
    let hi = (at + 300).min(left.len());
    let hi_r = (at + 300).min(right.len());
    format!(
        "first debug diff at byte {at}\n--- original ---\n{}\n--- reparsed ---\n{}",
        &left[lo..hi],
        &right[lo..hi_r]
    )
}

/// Print `src` (which must parse) with trivia under `options`.
#[must_use]
pub fn print_with(src: &str, options: &PrintOptions) -> String {
    let (document, trivia) =
        parse_with_trivia(src).unwrap_or_else(|e| panic!("fixture does not parse: {e}\n{src}"));
    print_document_with_trivia(&document, &trivia, options)
}

/// Print `src` under the default options.
#[must_use]
pub fn print_default(src: &str) -> String {
    print_with(src, &PrintOptions::default())
}

/// The round-trip + idempotence check. `Ok(printed)` on success,
/// `Err(report)` describing the first break on failure.
pub fn check(src: &str, options: &PrintOptions) -> Result<String, String> {
    let (mut document, trivia) =
        parse_with_trivia(src).map_err(|e| format!("parse refused: {e}"))?;
    let printed = print_document_with_trivia(&document, &trivia, options);
    let (mut reparsed, retrivia) = parse_with_trivia(&printed)
        .map_err(|e| format!("reparse refused: {e}\n--- printed ---\n{printed}"))?;
    zero_spans(&mut document);
    zero_spans(&mut reparsed);
    if document.statements != reparsed.statements {
        return Err(format!(
            "shape differs\n--- source ---\n{src}\n--- printed ---\n{printed}\n{}",
            debug_diff(
                &format!("{:?}", document.statements),
                &format!("{:?}", reparsed.statements)
            )
        ));
    }
    let reprinted = print_document_with_trivia(&reparsed, &retrivia, options);
    if reprinted != printed {
        return Err(format!(
            "not idempotent\n--- source ---\n{src}\n--- printed ---\n{printed}\n--- reprinted ---\n{reprinted}"
        ));
    }
    Ok(printed)
}

/// Assert the full round-trip + idempotence property for `src`.
pub fn assert_roundtrip(src: &str) {
    if let Err(report) = check(src, &PrintOptions::default()) {
        panic!("round-trip failed:\n{report}");
    }
}

/// Assert the property under non-default options.
pub fn assert_roundtrip_with(src: &str, options: &PrintOptions) {
    if let Err(report) = check(src, options) {
        panic!("round-trip failed:\n{report}");
    }
}

/// Assert the exact printed text under the default options.
pub fn assert_prints(src: &str, expected: &str) {
    assert_eq!(print_default(src), expected, "source:\n{src}");
}
