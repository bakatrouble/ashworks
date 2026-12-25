//! `-define` value evaluation (the Java generated-const model):
//! `Context.getConfigVarCode` emits `NS const name=<value>;` per
//! define (`Context.java:1677-1701`), the generated source is parsed
//! before the user file (`Parser.parseConfigValues`,
//! `Parser.java:6332-6355`), and `ConfigurationEvaluator` folds each
//! initializer with `fold_expressions` on
//! (`ConfigurationEvaluator.java:1240-1285`): binary/unary-`!`
//! folding over literal operands, every other shape non-constant
//! (`kError_NonConstantConfigInit`, `ErrorConstants.java:397`).
//! This module evaluates the entry-point define pairs once, in
//! order, into the splice table both parsers consume.

use super::ParseError;
use crate::ast::{Expr, ExprKind, Qualified, UnOp};
#[path = "define_fold.rs"]
pub(crate) mod define_fold;
use crate::diag::AscCode;
use crate::parser::chumsky::snippet::parse_expr_snippet;
pub(crate) use define_fold::{ConstVal, parse_number_text};
use define_fold::{binary_result_type, compute_binary, literal_type_name};
use std::collections::{HashMap, HashSet};

/// What a defined name splices at a read site: a folded literal
/// (the generated const's value, `ConfigurationEvaluator.
/// literalFromValue`) or the initializer expression itself for
/// reference-like initializers (bare identifiers, member and
/// qualified names — evaluated to a `ReferenceValue`, which the
/// reference registers with only the initializer diagnostic).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum DefineSplice {
    Const(ExprKind),
    Ref(Expr),
}

impl DefineSplice {
    /// The splice node at a read site spanning `span`
    /// (`NS` through the name, mirroring the hand parser's
    /// literal replacement span).
    pub(crate) fn at(&self, span: crate::lexer::Span) -> Expr {
        match self {
            DefineSplice::Const(kind) => Expr::new(kind.clone(), span),
            DefineSplice::Ref(expr) => {
                let mut expr = expr.clone();
                expr.span = span;
                expr
            }
        }
    }
}

/// Evaluated define table for one parse: splice nodes and folded
/// constants keyed by `(namespace, name)`, the config-namespace
/// set (`CONFIG` always, plus every namespace the define list
/// names — the generated `config namespace NS;` declarations,
/// `Context.java:1688-1695`), and the entry diagnostics
/// (non-constant initializers and unresolved config references
/// inside initializers, both anchored at the generated source's
/// 1:1 — `report_pos = false`, `Parser.java:6345`).
#[derive(Clone, Debug, Default)]
pub struct DefineSet {
    pub(crate) splices: HashMap<(String, String), DefineSplice>,
    pub(crate) consts: HashMap<(String, String), ConstVal>,
    /// Folded type name per const entry (`int`/`Number`/`String`/
    /// `Boolean`) for cast-position coercion diagnostics.
    pub const_types: HashMap<(String, String), &'static str>,
    pub(crate) config_ns: HashSet<String>,
    pub(crate) entry_errors: Vec<ParseError>,
}

impl DefineSet {
    #[must_use]
    pub(crate) fn is_config_ns(&self, ns: &str) -> bool {
        ns == "CONFIG" || self.config_ns.contains(ns)
    }

    /// Entry diagnostics in reference order (unresolved-reference
    /// `Access` before the initializer diagnostic at the same
    /// 1:1 position).
    fn diag(line_col: (u32, u32), message: String) -> ParseError {
        ParseError {
            offset: 0,
            line: line_col.0,
            column: line_col.1,
            message,
            code: AscCode::Uncoded,
            found: None,
        }
    }

    fn init_error() -> ParseError {
        Self::diag(
            (1, 1),
            "The initializer for a configuration value must be a compile time constant."
                .to_string(),
        )
    }

    fn access_error(name: &str) -> ParseError {
        Self::diag((1, 1), format!("Access of undefined property {name}."))
    }
}

/// Split an entry-point key into `(namespace, name)`; a bare name
/// is the historical `CONFIG` spelling.
fn split_key(key: &str) -> (String, String) {
    match key.split_once("::") {
        Some((ns, name)) => (ns.to_string(), name.to_string()),
        None => ("CONFIG".to_string(), key.to_string()),
    }
}

/// Evaluate `-define` pairs (in order, last duplicate wins — the
/// CLI layer folds duplicates before ASC sees them, and the port
/// entry points have always done the same) into a [`DefineSet`].
/// Malformed value text (unparseable as an expression statement,
/// `1.2.3`, `'unterminated`, empty) registers nothing and emits
/// nothing — the generated const fails to parse and the name is
/// simply absent (`Access` at each read).
#[must_use]
pub fn eval_define_values(defines: &[(String, String)]) -> DefineSet {
    let mut order: Vec<(String, String)> = Vec::new();
    let mut values: HashMap<(String, String), String> = HashMap::new();
    for (key, value) in defines {
        let pair = split_key(key);
        if let Some(pos) = order.iter().position(|p| *p == pair) {
            order.remove(pos);
        }
        order.push(pair.clone());
        values.insert(pair, value.clone());
    }
    let mut set = DefineSet {
        config_ns: order.iter().map(|(ns, _)| ns.clone()).collect(),
        ..DefineSet::default()
    };
    set.config_ns.insert("CONFIG".to_string());
    for pair in &order {
        let Some(text) = values.get(pair) else {
            continue;
        };
        let Some(expr) = parse_define_value(text) else {
            continue;
        };
        match eval_top(&expr, &set) {
            TopOut::Const(kind, val, type_name) => {
                set.splices.insert(pair.clone(), DefineSplice::Const(kind));
                set.consts.insert(pair.clone(), val);
                set.const_types.insert(pair.clone(), type_name);
            }
            TopOut::Ref => {
                set.splices
                    .insert(pair.clone(), DefineSplice::Ref(expr.clone()));
                set.entry_errors.push(DefineSet::init_error());
            }
            TopOut::Invalid(unresolved) => {
                if let Some(name) = unresolved {
                    set.entry_errors.push(DefineSet::access_error(&name));
                }
                set.entry_errors.push(DefineSet::init_error());
            }
        }
    }
    set
}

/// Parse one define value as an AS expression (the generated
/// const initializer). A trailing `;` is accepted and the rest
/// ignored (the generated `…=1;2;` splits into a second harmless
/// statement). `None` for malformed text.
fn parse_define_value(text: &str) -> Option<Expr> {
    // Prefix expression parse with the Chumsky grammar (the snippet
    // entry point stops mid-stream like the hand parser's
    // `parse_expr` + peek). Config reads stay qualified instead of
    // erroring (permissive): the fold resolves them afterwards, so
    // Access diagnostics are filtered out rather than rejecting.
    let (expr, parser_errors, lex_errors, ctx, consumed) = parse_expr_snippet(text);
    if !lex_errors.is_empty()
        || parser_errors
            .iter()
            .any(|e| !e.message.starts_with("Access of undefined property"))
    {
        return None;
    }
    let expr = expr?;
    match ctx[consumed].kind {
        crate::lexer::TokenKind::Eof | crate::lexer::TokenKind::Semi => Some(expr),
        _ => None,
    }
}

/// Top-level initializer classification (mirrors the
/// `VariableBindingNode` config path,
/// `ConfigurationEvaluator.java:1240-1285`).
enum TopOut {
    Const(ExprKind, ConstVal, &'static str),
    /// Reference-like initializer: registered, initializer
    /// diagnostic only.
    Ref,
    /// Non-constant: initializer diagnostic, name not registered
    /// (reads then report `Access` like an undefined name). The
    /// payload is an unresolved config reference inside the
    /// initializer, reported first at 1:1.
    Invalid(Option<String>),
}

/// Folded type name of a unary/binary initializer (the Java
/// `ObjectValue` type the fold constructs — probes in Round 8
/// follow-up): literal `-n`/`+n` keep the literal type, `!`
/// yields `Boolean`, binaries per `binary_result_type`.
#[expect(
    clippy::match_same_arms,
    reason = "each arm names its Java evaluator case explicitly"
)]
fn folded_type_name(expr: &Expr, set: &DefineSet) -> &'static str {
    match unwrap_paren(expr) {
        ExprKind::Unary { op: UnOp::Not, .. } => "Boolean",
        ExprKind::Unary { operand, .. } => match unwrap_paren(operand) {
            ExprKind::Number(t) => literal_type_name(t),
            _ => "Number",
        },
        ExprKind::Binary { op, left, right } => {
            let (Fold::Val(l), Fold::Val(r)) = (fold_operand(left, set), fold_operand(right, set))
            else {
                return "Number";
            };
            binary_result_type(*op, &l, &r)
        }
        ExprKind::Str(_) => "String",
        ExprKind::Bool(_) => "Boolean",
        ExprKind::Number(t) => literal_type_name(t),
        _ => "Number",
    }
}

#[expect(
    clippy::match_same_arms,
    reason = "each arm names its Java evaluator case explicitly"
)]
fn eval_top(expr: &Expr, set: &DefineSet) -> TopOut {
    match unwrap_paren(expr) {
        ExprKind::Number(_) | ExprKind::Str(_) | ExprKind::Bool(_) => {
            match fold_operand(expr, set) {
                Fold::Val(val) => {
                    let type_name = match unwrap_paren(expr) {
                        ExprKind::Number(t) => literal_type_name(t),
                        ExprKind::Str(_) => "String",
                        _ => "Boolean",
                    };
                    let kind = match &expr.kind {
                        ExprKind::Number(t) => ExprKind::Number(t.clone()),
                        ExprKind::Str(s) => ExprKind::Str(s.clone()),
                        ExprKind::Bool(b) => ExprKind::Bool(*b),
                        _ => val.to_kind(),
                    };
                    TopOut::Const(kind, val, type_name)
                }
                _ => TopOut::Invalid(None),
            }
        }
        ExprKind::Ident(_) | ExprKind::Member { .. } => TopOut::Ref,
        ExprKind::Qualified(q) if config_ref(q, set).is_some() => TopOut::Ref,
        ExprKind::Null => TopOut::Invalid(None),
        ExprKind::Unary { .. } | ExprKind::Binary { .. } => match fold_operand(expr, set) {
            Fold::Val(val) => TopOut::Const(val.to_kind(), val, folded_type_name(expr, set)),
            Fold::Unresolved(name) => TopOut::Invalid(Some(name)),
            Fold::RefLike | Fold::NullLike => TopOut::Invalid(None),
        },
        _ => TopOut::Invalid(None),
    }
}

/// Operand folding verdict (`foldRefValue` over a subexpression,
/// `ConfigurationEvaluator.java:996-1025`).
#[derive(Clone, PartialEq)]
enum Fold {
    Val(ConstVal),
    RefLike,
    NullLike,
    Unresolved(String),
}

fn unwrap_paren(expr: &Expr) -> &ExprKind {
    let mut cur = expr;
    loop {
        match &cur.kind {
            ExprKind::Paren(items) if items.len() == 1 => cur = &items[0],
            kind => return kind,
        }
    }
}

/// `(ns, name)` when `q` is a plain `ns::name` qualified
/// identifier whose qualifier is a config namespace.
fn config_ref(q: &Qualified, set: &DefineSet) -> Option<(String, String)> {
    let (ExprKind::Ident(ns), name, None, false) = (
        &q.qualifier.as_ref()?.kind,
        q.name.as_ref()?,
        &q.computed,
        q.is_attr,
    ) else {
        return None;
    };
    set.is_config_ns(ns.as_str())
        .then(|| (ns.to_string(), name.to_string()))
}

#[expect(
    clippy::match_same_arms,
    reason = "each arm names its Java evaluator case explicitly"
)]
fn fold_operand(expr: &Expr, set: &DefineSet) -> Fold {
    match unwrap_paren(expr) {
        ExprKind::Number(t) => {
            parse_number_text(t).map_or(Fold::NullLike, |n| Fold::Val(ConstVal::Num(n)))
        }
        ExprKind::Str(s) => Fold::Val(ConstVal::Str(s.clone())),
        ExprKind::Bool(b) => Fold::Val(ConstVal::Bool(*b)),
        ExprKind::Paren(_) => Fold::NullLike,
        ExprKind::Qualified(q) => match config_ref(q, set) {
            Some(pair) => {
                if let Some(val) = set.consts.get(&pair) {
                    Fold::Val(val.clone())
                } else if set.splices.contains_key(&pair) {
                    Fold::RefLike
                } else {
                    Fold::Unresolved(pair.1)
                }
            }
            None => Fold::RefLike,
        },
        ExprKind::Ident(_) | ExprKind::Member { .. } => Fold::RefLike,
        ExprKind::Unary { op, operand } => match op {
            UnOp::Not => match fold_operand(operand, set) {
                Fold::Val(v) => Fold::Val(ConstVal::Bool(!v.to_bool())),
                other => other,
            },
            // `-n`/`+n` fold only on a direct numeric literal
            // (the parser's literal folding; `-(1+2)` and
            // `-CONFIG::HEX` do not fold — probes).
            UnOp::Neg | UnOp::Plus => match unwrap_paren(operand) {
                ExprKind::Number(t) => parse_number_text(t).map_or(Fold::NullLike, |n| {
                    Fold::Val(ConstVal::Num(if *op == UnOp::Neg { -n } else { n }))
                }),
                _ => Fold::NullLike,
            },
            _ => Fold::NullLike,
        },
        ExprKind::Binary { op, left, right } => {
            let l = fold_operand(left, set);
            let r = fold_operand(right, set);
            match (l, r) {
                (Fold::Unresolved(n), _) => Fold::Unresolved(n),
                (_, Fold::Unresolved(n)) => Fold::Unresolved(n),
                (Fold::Val(lv), Fold::Val(rv)) => {
                    compute_binary(*op, &lv, &rv).map_or(Fold::NullLike, Fold::Val)
                }
                _ => Fold::NullLike,
            }
        }
        _ => Fold::NullLike,
    }
}

/// Attribute-list inclusion for blocks/directives: `compileDefinition`
/// defaults true and only a boolean-typed last attribute replaces
/// it (`AttributeListNode.java:68`,
/// `ConfigurationEvaluator.java:1198-1215`) — only a folded
/// `Bool(false)` drops; numbers/strings/reference values include.
/// `None` when the name is not config-defined at all.
#[must_use]
pub(crate) fn config_attr_include(set: &DefineSet, ns: &str, name: &str) -> Option<bool> {
    let pair = (ns.to_string(), name.to_string());
    if let Some(val) = set.consts.get(&pair) {
        return Some(!matches!(val, ConstVal::Bool(false)));
    }
    set.splices.contains_key(&pair).then_some(true)
}

/// Object/array element inclusion past the first item:
/// `evalArrayOrObjectArgList` keeps the element only when
/// `toBoolean` of the config value is true
/// (`ConfigurationEvaluator.java:191-225`). `None` when undefined.
#[must_use]
pub(crate) fn config_arg_include(set: &DefineSet, ns: &str, name: &str) -> Option<bool> {
    let pair = (ns.to_string(), name.to_string());
    if let Some(val) = set.consts.get(&pair) {
        return Some(val.to_bool());
    }
    set.splices.contains_key(&pair).then_some(false)
}
