//! Hand-build constructors for owned AST nodes (default spans,
//! unnumbered ids) so decompiler lowering and generators can
//! synthesize trees without struct-literal boilerplate.

use super::{BinaryOperator, ConstantKind, Expr, ExprKind, Statement, StatementKind};
use crate::as2::span::{Span, Spanned};

impl Spanned<ExprKind> {
    /// Identifier expression with a default span (hand-built trees).
    #[must_use]
    pub fn ident(name: impl Into<String>) -> Self {
        Self::new(
            Span::default(),
            ExprKind::Constant(ConstantKind::identifier(name)),
        )
    }

    /// String-literal expression (canonical printer quoting).
    #[must_use]
    pub fn string(value: impl Into<String>) -> Self {
        Self::new(
            Span::default(),
            ExprKind::Constant(ConstantKind::string(value)),
        )
    }

    /// Integer-literal expression with canonical spelling.
    #[must_use]
    pub fn integer(value: i32) -> Self {
        Self::new(
            Span::default(),
            ExprKind::Constant(ConstantKind::integer(value)),
        )
    }

    /// Float-literal expression with canonical spelling.
    #[must_use]
    pub fn float(value: f64) -> Self {
        Self::new(
            Span::default(),
            ExprKind::Constant(ConstantKind::float(value)),
        )
    }

    #[must_use]
    pub fn call(name: Expr, args: Vec<Expr>) -> Self {
        Self::new(
            Span::default(),
            ExprKind::Call {
                name: Box::new(name),
                args,
            },
        )
    }

    /// `new name(args)` expression.
    #[must_use]
    pub fn construct(name: Expr, args: Vec<Expr>) -> Self {
        Self::new(
            Span::default(),
            ExprKind::New {
                name: Box::new(name),
                args,
            },
        )
    }

    /// `object.name` field access (child is a string constant, as
    /// the parser builds `.name` steps).
    #[must_use]
    pub fn field(object: Expr, name: impl Into<String>) -> Self {
        Self::new(
            Span::default(),
            ExprKind::Field(Box::new(object), Box::new(Self::string(name))),
        )
    }

    /// `base?.name` optional-chaining access (`name` follows the
    /// [`Self::field`] child convention).
    #[must_use]
    pub fn null_conditional(base: Expr, name: impl Into<String>) -> Self {
        Self::new(
            Span::default(),
            ExprKind::NullConditional {
                base: Box::new(base),
                name: Box::new(Self::string(name)),
            },
        )
    }

    /// `object.<params>` type application.
    #[must_use]
    pub fn apply_type(object: Expr, params: Vec<Expr>) -> Self {
        Self::new(
            Span::default(),
            ExprKind::ApplyType {
                object: Box::new(object),
                params,
            },
        )
    }

    /// `object..name` descendants access.
    #[must_use]
    pub fn descendants(object: Expr, name: Expr) -> Self {
        Self::new(
            Span::default(),
            ExprKind::Descendants {
                object: Box::new(object),
                name: Box::new(name),
            },
        )
    }

    /// `object.(predicate)` E4X filter.
    #[must_use]
    pub fn filter(object: Expr, predicate: Expr) -> Self {
        Self::new(
            Span::default(),
            ExprKind::Filter {
                object: Box::new(object),
                predicate: Box::new(predicate),
            },
        )
    }

    #[must_use]
    pub fn binary(op: BinaryOperator, left: Expr, right: Expr) -> Self {
        Self::new(
            Span::default(),
            ExprKind::BinaryOperator(op, Box::new(left), Box::new(right)),
        )
    }

    /// Decompiler pseudo-call (`§§pop()` …); printer passthrough.
    #[must_use]
    pub fn pseudo_call(name: impl Into<String>, args: Vec<Expr>) -> Self {
        Self::new(
            Span::default(),
            ExprKind::PseudoCall {
                name: name.into(),
                args,
            },
        )
    }

    /// Opaque rendered text; printer passthrough.
    #[must_use]
    pub fn raw_text(text: impl Into<String>) -> Self {
        Self::new(Span::default(), ExprKind::RawText(text.into()))
    }

    /// Decompiler placeholder marker text; printer passthrough.
    #[must_use]
    pub fn placeholder(text: impl Into<String>) -> Self {
        Self::new(Span::default(), ExprKind::Placeholder(text.into()))
    }
}

impl Spanned<StatementKind> {
    /// Expression statement (span borrowed from the expression).
    #[must_use]
    pub fn expr_stmt(expr: Expr) -> Self {
        let span = expr.span;
        Self::new(span, StatementKind::Expr(expr))
    }

    #[must_use]
    pub fn block(statements: Vec<Statement>) -> Self {
        Self::new(Span::default(), StatementKind::Block(statements))
    }

    #[must_use]
    pub fn labeled(label: impl Into<String>, body: Statement) -> Self {
        Self::new(
            Span::default(),
            StatementKind::Labeled {
                label: label.into(),
                body: Box::new(body),
            },
        )
    }

    /// Opaque rendered text; printer passthrough.
    #[must_use]
    pub fn raw_text(text: impl Into<String>) -> Self {
        Self::new(Span::default(), StatementKind::RawText(text.into()))
    }

    /// Decompiler placeholder marker text; printer passthrough.
    #[must_use]
    pub fn placeholder(text: impl Into<String>) -> Self {
        Self::new(Span::default(), StatementKind::Placeholder(text.into()))
    }
}
