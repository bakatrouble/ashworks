//! `[...]` metadata annotations on definitions. Mirrors
//! `macromedia.asc.parser.MetaDataNode` plus the
//! `MetaDataEvaluator.KeyValuePair` / `KeylessValue` value shapes the
//! evaluator derives from the bracket array literal.
//!
//! The parser stores annotations in source order; the ABC emitter
//! attaches them to traits in reverse order (mirrors
//! `NodeFactory.statementList`, whose backward scan of preceding
//! metadata nodes `push_back`s each onto the definition —
//! last-in-source first-out on the trait).

use super::expr::{Expr, ExprKind};
use super::member::SelectorKind;
use crate::as3::span::Span;
use ash_ids::Symbol;

/// One metadata argument: `key=value` (`Some(key)`) or a bare
/// keyless value (`None`, pool key index 0 in ABC).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetaItem {
    pub key: Option<Symbol>,
    pub value: String,
}

/// One `[...]` annotation (`id` plus its arguments in source order).
/// `span` is the bracket token position (the `AttributeListNode`
/// position the reference debug position carries for a definition);
/// equality ignores it (synthetic entries derive no source position).
#[derive(Clone, Debug)]
pub struct MetaData {
    pub id: Symbol,
    pub items: Vec<MetaItem>,
    pub span: Span,
}

impl PartialEq for MetaData {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.items == other.items
    }
}

impl Eq for MetaData {}

impl MetaData {
    /// Derive metadata from a parsed `[...]` array literal (the shape
    /// `Parser.parseMetaData` → `parseArrayLiteral` produces and
    /// `MetaDataEvaluator.evaluate(MetaDataNode)` walks). Returns
    /// `None` for shapes the evaluator rejects (`InvalidMetaData` /
    /// more-than-one-element): the diagnostics passes report those,
    /// and no metadata reaches ABC for them.
    #[must_use]
    pub fn from_array(expr: &Expr) -> Option<Self> {
        let ExprKind::Array(items) = &expr.kind else {
            return None;
        };
        let [only] = items.as_slice() else {
            return None;
        };
        match &only.kind {
            ExprKind::Ident(name) => Some(Self {
                id: *name,
                items: Vec::new(),
                span: expr.span,
            }),
            ExprKind::Call { callee, args } => {
                let id = name_of(callee)?;
                let mut items = Vec::with_capacity(args.len());
                for arg in args {
                    items.push(item_of(arg)?);
                }
                Some(Self {
                    id,
                    items,
                    span: expr.span,
                })
            }
            _ => None,
        }
    }
}

/// The simple name a metadata id / key / keyless identifier evaluates
/// to (mirrors `MetaDataEvaluator`: `IdentifierNode` → its name,
/// `QualifiedIdentifierNode` → the simple name only, member access
/// `a.b` → the selector name `b`).
fn name_of(expr: &Expr) -> Option<Symbol> {
    match &expr.kind {
        ExprKind::Ident(name) => Some(*name),
        ExprKind::Qualified(q) => q.name,
        ExprKind::Member { selector, .. } => selector_name(&selector.kind),
        _ => None,
    }
}

fn selector_name(kind: &SelectorKind) -> Option<Symbol> {
    match kind {
        SelectorKind::Name(name) => Some(*name),
        SelectorKind::Qualified(q) => q.name,
        _ => None,
    }
}

/// One call argument as a keyless value string (mirrors the
/// `KeylessValue` evaluators: literals keep their source text —
/// numbers raw (`0x10`, `010`, `.5`), booleans/null spelled out,
/// regexps `/pat/flags`; signed numbers fold their sign).
fn value_of(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Str(s) => Some(s.clone()),
        ExprKind::Number(raw) => Some(raw.clone()),
        ExprKind::Bool(b) => Some(if *b { "true" } else { "false" }.to_string()),
        ExprKind::Null => Some("null".to_string()),
        ExprKind::Regex { pattern, flags } => Some(format!("/{pattern}/{flags}")),
        ExprKind::Unary { op, operand } => signed_number(*op, operand),
        ExprKind::Ident(_) | ExprKind::Qualified(_) | ExprKind::Member { .. } => {
            name_of(expr).map(|name| name.to_string())
        }
        _ => None,
    }
}

/// Signed numeric literal text (`-5`, `- 6` → `-6`, `+5` → `5`):
/// unary `+`/`-` over a number folds into the literal text.
fn signed_number(op: super::expr::UnOp, operand: &Expr) -> Option<String> {
    use super::expr::UnOp;
    let inner = match &operand.kind {
        ExprKind::Number(raw) => raw.clone(),
        ExprKind::Unary {
            op: inner_op,
            operand,
        } => signed_number(*inner_op, operand)?,
        _ => return None,
    };
    Some(match op {
        UnOp::Neg => format!("-{inner}"),
        UnOp::Plus => inner,
        _ => return None,
    })
}

/// One call argument: `key=value` (`Assign` with `Eq`) or keyless.
fn item_of(expr: &Expr) -> Option<MetaItem> {
    match &expr.kind {
        ExprKind::Assign {
            op: super::expr::AssignOp::Eq,
            target,
            value,
        } => Some(MetaItem {
            key: Some(name_of(target)?),
            value: value_of(value)?,
        }),
        _ => Some(MetaItem {
            key: None,
            value: value_of(expr)?,
        }),
    }
}
