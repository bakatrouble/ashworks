//! First/last printed characters of expressions, for the
//! token-merge hazard checks in `expr`.

use ash_as2::ast::{Affix, ConstantKind, Expr, ExprKind, UnaryOperator};
use ash_as2::tokens::Keyword;

/// First character the printed form starts with (merge hazards).
pub(crate) fn first_char(expr: &Expr) -> Option<char> {
    match &expr.value {
        ExprKind::Constant(kind) => constant_first_char(kind),
        ExprKind::New { .. } => Some('n'),
        ExprKind::Call { name, .. } => first_char(name),
        ExprKind::BinaryOperator(_, left, _) => first_char(left),
        ExprKind::UnaryOperator(op, operand) => match op {
            UnaryOperator::Sub | UnaryOperator::Decrement(Affix::Prefix) => Some('-'),
            UnaryOperator::Add | UnaryOperator::Increment(Affix::Prefix) => Some('+'),
            UnaryOperator::BitNot => Some('~'),
            UnaryOperator::LogicalNot => Some('!'),
            UnaryOperator::Increment(Affix::Postfix) | UnaryOperator::Decrement(Affix::Postfix) => {
                first_char(operand)
            }
        },
        ExprKind::Parenthesis(_) => Some('('),
        ExprKind::Comma(items) if !items.is_empty() => Some('('),
        ExprKind::Comma(_) => None,
        ExprKind::Declare(_) | ExprKind::Void(_) => Some('v'),
        ExprKind::GetVariable(_) => Some('g'),
        ExprKind::SetVariable(_, _) => Some('s'),
        ExprKind::Ternary { condition, .. } => first_char(condition),
        ExprKind::InitObject(_) => Some('{'),
        ExprKind::InitArray(_) => Some('['),
        ExprKind::Field(object, _) => first_char(object),
        ExprKind::NullConditional { base, .. }
        | ExprKind::ApplyType { object: base, .. }
        | ExprKind::Descendants { object: base, .. }
        | ExprKind::Filter { object: base, .. } => first_char(base),
        ExprKind::TypeOf(_) => Some('t'),
        ExprKind::Delete(_) => Some('d'),
        ExprKind::Function(_) => Some('f'),
        ExprKind::PseudoCall { name, .. } => name.chars().next(),
        ExprKind::RawText(raw) | ExprKind::Placeholder(raw) => raw.chars().next(),
    }
}

fn constant_first_char(kind: &ConstantKind) -> Option<char> {
    match kind {
        ConstantKind::String(_) => Some('"'),
        ConstantKind::Identifier(text) => text.chars().next(),
        ConstantKind::Integer(lit) => lit
            .raw
            .chars()
            .next()
            .or_else(|| lit.value.to_string().chars().next()),
        ConstantKind::Float(lit) => lit
            .raw
            .chars()
            .next()
            .or_else(|| format!("{:?}", lit.value).chars().next()),
    }
}

/// Last character the printed form ends with (merge hazards).
pub(crate) fn last_char(expr: &Expr) -> Option<char> {
    match &expr.value {
        ExprKind::Constant(kind) => constant_last_char(kind),
        ExprKind::Call { .. }
        | ExprKind::New { .. }
        | ExprKind::Parenthesis(_)
        | ExprKind::GetVariable(_)
        | ExprKind::SetVariable(_, _)
        | ExprKind::Filter { .. }
        | ExprKind::PseudoCall { .. } => Some(')'),
        ExprKind::BinaryOperator(_, _, right) => last_char(right),
        ExprKind::UnaryOperator(op, operand) => match op {
            UnaryOperator::Increment(Affix::Postfix) => Some('+'),
            UnaryOperator::Decrement(Affix::Postfix) => Some('-'),
            _ => last_char(operand),
        },
        ExprKind::Comma(items) if !items.is_empty() => Some(')'),
        ExprKind::Comma(_) => None,
        ExprKind::Declare(decl) => match &decl.as_ref().value.value {
            Some(value) => last_char(value),
            None => decl.as_ref().value.name.value.chars().last(),
        },
        ExprKind::Ternary { no, .. } => last_char(no),
        ExprKind::InitObject(_) | ExprKind::Function(_) => Some('}'),
        ExprKind::InitArray(_) => Some(']'),
        ExprKind::Field(_, field) => match dot_field_name(field) {
            Some(name) => name.chars().last(),
            None => Some(']'),
        },
        ExprKind::NullConditional { name, .. } => match dot_field_name(name) {
            Some(field) => field.chars().last(),
            None => Some(']'),
        },
        ExprKind::ApplyType { .. } => Some('>'),
        ExprKind::Descendants { name, .. } => last_char(name),
        ExprKind::TypeOf(inner) | ExprKind::Delete(inner) | ExprKind::Void(inner) => {
            last_char(inner)
        }
        ExprKind::RawText(raw) | ExprKind::Placeholder(raw) => raw.chars().last(),
    }
}

fn constant_last_char(kind: &ConstantKind) -> Option<char> {
    match kind {
        ConstantKind::String(_) => Some('"'),
        ConstantKind::Identifier(text) => text.chars().last(),
        ConstantKind::Integer(lit) => lit
            .raw
            .chars()
            .last()
            .or_else(|| lit.value.to_string().chars().last()),
        ConstantKind::Float(lit) => lit
            .raw
            .chars()
            .last()
            .or_else(|| format!("{:?}", lit.value).chars().last()),
    }
}

/// The dot-form field name for a `Field` second operand, when it
/// prints as `.name` (see `expr::field_doc`): a string constant
/// whose text is a plain, non-keyword identifier.
pub(crate) fn dot_field_name(field: &Expr) -> Option<&str> {
    let ExprKind::Constant(ConstantKind::String(name)) = &field.value else {
        return None;
    };
    if is_plain_ident(name) && Keyword::from_text(name).is_none() {
        Some(name)
    } else {
        None
    }
}

/// Lexer identifier shape (`[_$A-Za-z][_$A-Za-z0-9]*`).
pub(crate) fn is_plain_ident(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if first == '_' || first == '$' || first.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|ch| ch == '_' || ch == '$' || ch.is_ascii_alphanumeric())
}
