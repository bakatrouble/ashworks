//! First/last printed characters of expressions, for the
//! token-merge hazard checks in `expr`.

use ash_asc_parser::ast::{Expr, ExprKind, Qualified, SelectorKind, UnOp};

/// First character the printed form starts with (merge hazards).
pub(crate) fn first_char(expr: &Expr) -> Option<char> {
    match &expr.kind {
        ExprKind::Number(raw)
        | ExprKind::Decimal(raw)
        | ExprKind::RawText(raw)
        | ExprKind::Placeholder(raw) => raw.chars().next(),
        ExprKind::Error(message) => message.chars().next(),
        ExprKind::Str(_) => Some('"'),
        ExprKind::Regex { .. } => Some('/'),
        ExprKind::Xml { .. } => Some('<'),
        ExprKind::Bool(value) => Some(if *value { 't' } else { 'f' }),
        ExprKind::Null | ExprKind::Vector { .. } | ExprKind::New { .. } => Some('n'),
        ExprKind::Ident(name) => name.as_str().chars().next(),
        ExprKind::This => Some('t'),
        ExprKind::Super => Some('s'),
        ExprKind::Undefined => Some('u'),
        ExprKind::NaN | ExprKind::DecimalNaN => Some('N'),
        ExprKind::PseudoCall { name, .. } => name.chars().next(),
        ExprKind::Array(_) => Some('['),
        ExprKind::Object(_) => Some('{'),
        ExprKind::Function(_) => Some('f'),
        ExprKind::Member { base, .. } => first_char(base),
        ExprKind::Qualified(qualified) => {
            if qualified.is_attr {
                Some('@')
            } else if let Some(qualifier) = &qualified.qualifier {
                first_char(qualifier)
            } else if qualified.name.is_some() {
                qualified.name.and_then(|n| n.as_str().chars().next())
            } else {
                Some('[')
            }
        }
        ExprKind::Call { callee, .. } => first_char(callee),
        ExprKind::Assign { target, .. } => first_char(target),
        ExprKind::Binary { left, .. } => first_char(left),
        ExprKind::Unary { op, operand } => match op {
            UnOp::Neg | UnOp::PreDec => Some('-'),
            UnOp::Plus | UnOp::PreInc => Some('+'),
            UnOp::Not => Some('!'),
            UnOp::BitNot => Some('~'),
            UnOp::Typeof => Some('t'),
            UnOp::PostInc | UnOp::PostDec => first_char(operand),
        },
        ExprKind::Conditional { cond, .. } => first_char(cond),
        ExprKind::Paren(_) => Some('('),
        ExprKind::Delete(_) => Some('d'),
        ExprKind::Void(_) => Some('v'),
        ExprKind::As { value, .. }
        | ExprKind::Is { value, .. }
        | ExprKind::InstanceOf { value, .. } => first_char(value),
        ExprKind::Box(inner) | ExprKind::ToObject(inner) | ExprKind::Coerce { expr: inner, .. } => {
            first_char(inner)
        }
        ExprKind::Iterator(iterator) => first_char(&iterator.object),
    }
}

/// Last character the printed form ends with (merge hazards).
pub(crate) fn last_char(expr: &Expr) -> Option<char> {
    match &expr.kind {
        ExprKind::Number(raw)
        | ExprKind::Decimal(raw)
        | ExprKind::RawText(raw)
        | ExprKind::Placeholder(raw) => raw.chars().last(),
        ExprKind::Error(message) => message.chars().last(),
        ExprKind::Str(_) => Some('"'),
        ExprKind::Regex { flags, .. } => flags.chars().last().or(Some('/')),
        ExprKind::Xml { .. } => Some('>'),
        ExprKind::Bool(_) => Some('e'),
        ExprKind::Null => Some('l'),
        ExprKind::Ident(name) => name.as_str().chars().last(),
        ExprKind::This => Some('s'),
        ExprKind::Super => Some('r'),
        ExprKind::Undefined => Some('d'),
        ExprKind::NaN | ExprKind::DecimalNaN => Some('N'),
        ExprKind::Array(_) | ExprKind::Vector { .. } => Some(']'),
        ExprKind::Object(_) | ExprKind::Function(_) => Some('}'),
        ExprKind::Member { selector, .. } => selector_last_char(&selector.kind),
        ExprKind::Qualified(qualified) => qualified_last_char(qualified),
        ExprKind::PseudoCall { .. }
        | ExprKind::Paren(_)
        | ExprKind::Call { .. }
        | ExprKind::New { .. } => Some(')'),
        ExprKind::Assign { value, .. } => last_char(value),
        ExprKind::Binary { right, .. } => last_char(right),
        ExprKind::Unary { op, operand } => match op {
            UnOp::PostInc => Some('+'),
            UnOp::PostDec => Some('-'),
            _ => last_char(operand),
        },
        ExprKind::Conditional { else_branch, .. } => last_char(else_branch),
        ExprKind::As { ty, .. } | ExprKind::Is { ty, .. } | ExprKind::InstanceOf { ty, .. } => {
            ty.printed().chars().last().or(Some('*'))
        }
        ExprKind::Delete(inner)
        | ExprKind::Void(inner)
        | ExprKind::Box(inner)
        | ExprKind::ToObject(inner)
        | ExprKind::Coerce { expr: inner, .. } => last_char(inner),
        ExprKind::Iterator(iterator) => last_char(&iterator.object),
    }
}

fn selector_last_char(kind: &SelectorKind) -> Option<char> {
    match kind {
        SelectorKind::Name(name) => name.as_str().chars().last(),
        SelectorKind::Computed(_) => Some(']'),
        SelectorKind::Qualified(qualified) => qualified_last_char(qualified),
        SelectorKind::Descendants(inner) | SelectorKind::NullCond(inner) => {
            selector_last_char(inner)
        }
        SelectorKind::Filter(_) => Some(')'),
        SelectorKind::ApplyType(_) => Some('>'),
    }
}

fn qualified_last_char(qualified: &Qualified) -> Option<char> {
    if let Some(name) = qualified.name {
        name.as_str().chars().last()
    } else if qualified.computed.is_some() {
        Some(']')
    } else {
        Some('*')
    }
}
