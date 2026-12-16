//! Folded-constant arithmetic for `-define` values (the
//! `ConfigurationEvaluator` binary/unary folding rules,
//! `ConfigurationEvaluator.java:441-660`).

use crate::ast::{BinOp, ExprKind};
use crate::lexer::TokenKind;

/// A folded compile-time constant (`ObjectValue` with a value:
/// number, string, or boolean — `null` never folds, its evaluator
/// returns `null`, `ConfigurationEvaluator.java:151-153`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ConstVal {
    Num(f64),
    Str(String),
    Bool(bool),
}

impl ConstVal {
    #[must_use]
    pub(crate) fn to_kind(&self) -> ExprKind {
        match self {
            ConstVal::Num(n) => ExprKind::Number(format_number(*n)),
            ConstVal::Str(s) => ExprKind::Str(s.clone()),
            ConstVal::Bool(b) => ExprKind::Bool(*b),
        }
    }

    /// `toBoolean` (`ConfigurationEvaluator.java:295-320`).
    #[must_use]
    pub(crate) fn to_bool(&self) -> bool {
        match self {
            ConstVal::Bool(b) => *b,
            ConstVal::Str(s) => !s.is_empty(),
            ConstVal::Num(n) => !n.is_nan() && *n != 0.0,
        }
    }

    /// `toNumber` (`ConfigurationEvaluator.java:340-365`): booleans
    /// 1/0, numeric strings parsed, other strings `NaN`.
    #[must_use]
    pub(crate) fn to_number(&self) -> f64 {
        match self {
            ConstVal::Bool(b) => f64::from(*b),
            ConstVal::Num(n) => *n,
            ConstVal::Str(s) => parse_number_text(s).unwrap_or(f64::NAN),
        }
    }

    /// `toInt` (`:367-380`, via `toNumber`).
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java (int) cast of a double truncates toward zero"
    )]
    #[must_use]
    pub(crate) fn to_int(&self) -> i32 {
        let d = self.to_number();
        if d.is_nan() || d.is_infinite() || d == 0.0 {
            0
        } else {
            d as i32
        }
    }

    /// `toUInt` (`:382-395`, via `toNumber`).
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Java (long) cast of a double truncates toward zero"
    )]
    #[must_use]
    pub(crate) fn to_uint(&self) -> u32 {
        let d = self.to_number();
        if d.is_nan() || d.is_infinite() || d == 0.0 {
            0
        } else {
            d as u32
        }
    }

    /// `toString` (`:322-338`).
    #[must_use]
    pub(crate) fn to_text(&self) -> String {
        match self {
            ConstVal::Bool(b) => if *b { "true" } else { "false" }.to_string(),
            ConstVal::Str(s) => s.clone(),
            ConstVal::Num(n) => format_number(*n),
        }
    }
}

/// AS numeric literal text → `f64` (hex via `0x`, else Rust parse,
/// which covers decimal/scientific forms the lexer emits).
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    reason = "hex literals widen to f64 exactly as Double.parseDouble does"
)]
pub(crate) fn parse_number_text(text: &str) -> Option<f64> {
    let t = text.trim();
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return i64::from_str_radix(hex, 16).ok().map(|v| v as f64);
    }
    t.parse::<f64>().ok()
}

/// `BinaryExpressionNode` folding with `fold_expressions`
/// (`ConfigurationEvaluator.java:441-660`): `+` numeric-or-string,
/// `-`/`*`/`/`/`%` numeric, `&&`/`||` boolean, `==`/`!=` compare,
/// relational via numeric less-than, shifts/bitwise via `toInt`.
/// Strict equality and `in` have no case and do not fold.
pub(crate) fn compute_binary(op: BinOp, l: &ConstVal, r: &ConstVal) -> Option<ConstVal> {
    let num = |v: &ConstVal| v.to_number();
    let val = match op {
        BinOp::Add => {
            if matches!(l, ConstVal::Num(_)) && matches!(r, ConstVal::Num(_)) {
                ConstVal::Num(num(l) + num(r))
            } else if matches!(l, ConstVal::Str(_)) || matches!(r, ConstVal::Str(_)) {
                ConstVal::Str(format!("{}{}", l.to_text(), r.to_text()))
            } else {
                return None;
            }
        }
        BinOp::Sub => ConstVal::Num(num(l) - num(r)),
        BinOp::Mul => ConstVal::Num(num(l) * num(r)),
        BinOp::Div => ConstVal::Num(num(l) / num(r)),
        BinOp::Mod => ConstVal::Num(num(l) % num(r)),
        BinOp::And => ConstVal::Bool(l.to_bool() && r.to_bool()),
        BinOp::Or => ConstVal::Bool(l.to_bool() || r.to_bool()),
        BinOp::EqEq | BinOp::BangEq => {
            let eq = const_eq(l, r);
            ConstVal::Bool(if op == BinOp::EqEq { eq } else { !eq })
        }
        BinOp::Lt => ConstVal::Bool(less_than(l, r) == Some(true)),
        BinOp::Gt => ConstVal::Bool(less_than(r, l) == Some(true)),
        BinOp::LtEq => ConstVal::Bool(less_than(r, l) != Some(true)),
        BinOp::GtEq => ConstVal::Bool(less_than(l, r) != Some(true)),
        BinOp::Shl => ConstVal::Num(f64::from(l.to_int() << (r.to_int() & 0x1f))),
        BinOp::Shr => ConstVal::Num(f64::from(l.to_int() >> (r.to_int() & 0x1f))),
        BinOp::ShrU => ConstVal::Num(f64::from(l.to_uint() >> (r.to_uint() & 0x1f))),
        BinOp::BitAnd => ConstVal::Num(f64::from(l.to_int() & r.to_int())),
        BinOp::BitOr => ConstVal::Num(f64::from(l.to_int() | r.to_int())),
        BinOp::BitXor => ConstVal::Num(f64::from(l.to_int() ^ r.to_int())),
        BinOp::EqEqEq | BinOp::BangEqEq | BinOp::In => return None,
    };
    Some(val)
}

/// `compare()` (`ConfigurationEvaluator.java:710-760`): same-type
/// value comparison, mixed numeric/string/boolean via numbers.
fn const_eq(l: &ConstVal, r: &ConstVal) -> bool {
    match (l, r) {
        (ConstVal::Num(a), ConstVal::Num(b)) => a == b,
        (ConstVal::Str(a), ConstVal::Str(b)) => a == b,
        (ConstVal::Bool(a), ConstVal::Bool(b)) => a == b,
        _ => l.to_number() == r.to_number(),
    }
}

/// `lessthan()` (`ConfigurationEvaluator.java:662-690`): numeric,
/// `NaN` on either side is UNDEFINED (`None`).
fn less_than(l: &ConstVal, r: &ConstVal) -> Option<bool> {
    let (ld, rd) = (l.to_number(), r.to_number());
    if ld.is_nan() || rd.is_nan() {
        return None;
    }
    Some(ld < rd)
}

/// Folded-number literal text (`Double.toString` through the
/// emitter's number-literal reader): integral values print plain,
/// infinities/NaN by name.
#[allow(
    clippy::cast_possible_truncation,
    reason = "integral values print plain via the i64 fast path"
)]
fn format_number(n: f64) -> String {
    if n.is_nan() {
        return "NaN".to_string();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if n.fract() == 0.0 && n.abs() <= 9.007_199_254_740_992e15 {
        return format!("{}", n as i64);
    }
    format!("{n}")
}

/// Java literal-number typing for a folded define value
/// (`getValueOfNumberLiteral`): integer text fitting `i32`
/// (hex included) is `int`; floats/exponents and out-of-range
/// integers are `Number` (reference cast probes: `4294967295`
/// and `2147483648` read `Number`, `0x10` reads `int`).
#[must_use]
pub(crate) fn literal_type_name(text: &str) -> &'static str {
    let t = text.trim();
    // Suffix forcing (`ActionBlockEmitter.java:1766,1770-1778`):
    // `i`/`u` on integer literals set the literal type directly.
    // (`parse_number_text` keeps its Java string-coercion meaning
    // and does not strip suffixes — same stance as `m`/`d`.)
    if t.ends_with('u') {
        return "uint";
    }
    if t.ends_with('i') {
        return "int";
    }
    if t.bytes().any(|b| matches!(b, b'.' | b'e' | b'E'))
        && !t.starts_with("0x")
        && !t.starts_with("0X")
    {
        return "Number";
    }
    let value = if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        i64::from_str_radix(hex, 16).ok()
    } else {
        t.parse::<i64>().ok()
    };
    match value {
        Some(v) if (i64::from(i32::MIN)..=i64::from(i32::MAX)).contains(&v) => "int",
        _ => "Number",
    }
}

/// Folded binary result type for the cast-coercion diagnostic
/// (`ConfigurationEvaluator.java:441-660` ObjectValue types;
/// `>>>` reads `Number` in reference probes despite the
/// `intType` construction — the literal re-read decides).
#[must_use]
pub(crate) fn binary_result_type(op: BinOp, l: &ConstVal, r: &ConstVal) -> &'static str {
    match op {
        BinOp::Add => {
            if matches!(l, ConstVal::Str(_)) || matches!(r, ConstVal::Str(_)) {
                "String"
            } else {
                "Number"
            }
        }
        BinOp::Sub
        | BinOp::Mul
        | BinOp::Div
        | BinOp::Mod
        | BinOp::ShrU
        | BinOp::EqEqEq
        | BinOp::BangEqEq
        | BinOp::In => "Number",
        BinOp::And
        | BinOp::Or
        | BinOp::EqEq
        | BinOp::BangEq
        | BinOp::Lt
        | BinOp::LtEq
        | BinOp::Gt
        | BinOp::GtEq => "Boolean",
        BinOp::Shl | BinOp::Shr | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => "int",
    }
}

/// Array-element starter after a config prefix: an expression
/// starter that is not a continuation (`.`/`[`/`(` bind to the
/// config value instead).
pub(crate) fn array_starter(k: &TokenKind) -> bool {
    starts_expr(k)
        && !matches!(
            k,
            TokenKind::Comma
                | TokenKind::RBracket
                | TokenKind::Dot
                | TokenKind::DotDot
                | TokenKind::ColonColon
                | TokenKind::LBracket
                | TokenKind::LParen
        )
}

/// Object-field starter after a config prefix.
pub(crate) fn field_starter(k: &TokenKind) -> bool {
    matches!(
        k,
        TokenKind::Ident(_) | TokenKind::Str(_) | TokenKind::Number(_)
    )
}

/// Tokens that can start an assignment expression (the token
/// after an array config-attribute prefix).
pub(crate) fn starts_expr(k: &TokenKind) -> bool {
    matches!(
        k,
        TokenKind::Ident(_)
            | TokenKind::Number(_)
            | TokenKind::Str(_)
            | TokenKind::Regex { .. }
            | TokenKind::Xml { .. }
            | TokenKind::KwTrue
            | TokenKind::KwFalse
            | TokenKind::KwNull
            | TokenKind::KwThis
            | TokenKind::KwSuper
            | TokenKind::KwFunction
            | TokenKind::KwNew
            | TokenKind::KwVoid
            | TokenKind::KwTypeof
            | TokenKind::KwDelete
            | TokenKind::Minus
            | TokenKind::Plus
            | TokenKind::Bang
            | TokenKind::Tilde
            | TokenKind::PlusPlus
            | TokenKind::MinusMinus
            | TokenKind::LBrace
    )
}
