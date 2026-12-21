//! Derived spans for statement-level nodes ([`Stmt::span`],
//! [`Case::span`], [`Catch::span`]). Kept out of `stmt.rs` for the
//! layout cap; the unions here feed span-matching consumers (the
//! trivia side table) only — diagnostics use stored child spans.

use super::stmt::{Case, Catch, ForInBinding, ForInit, Stmt, StmtKind};
use crate::as3::span::Span;

impl Stmt {
    /// Source span covering this statement, derived from the spans
    /// its kind stores (keyword spans where kept, child spans
    /// otherwise). Statements carry no span field of their own, so
    /// this is an approximation for span-matching consumers (the
    /// trivia side table): diagnostics keep using the precise
    /// child spans. Spanless kinds (`Empty`, `Include`, …) and
    /// hand-built trees yield the zero span.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per statement kind; exhaustive derived-span table"
    )]
    #[must_use]
    pub fn span(&self) -> Span {
        match &self.kind {
            StmtKind::Block(stmts) => span_union(stmts.iter().map(Stmt::span)),
            StmtKind::Empty
            | StmtKind::Include(_)
            | StmtKind::UsePragma(_)
            | StmtKind::BinaryDef(_)
            | StmtKind::RawText(_)
            | StmtKind::Comment(_)
            | StmtKind::Error(_) => Span::default(),
            StmtKind::Expr(expr) | StmtKind::Throw(expr) | StmtKind::DefaultXmlNamespace(expr) => {
                expr.span
            }
            StmtKind::Var(def) => {
                span_union(std::iter::once(def.span).chain(def.metadata.iter().map(|m| m.span)))
            }
            StmtKind::Function(def) => span_union(
                std::iter::once(def.span)
                    .chain(def.metadata.iter().map(|m| m.span))
                    .chain(def.close_span),
            ),
            StmtKind::Class(def) => span_union(
                std::iter::once(def.span)
                    .chain(def.metadata.iter().map(|m| m.span))
                    .chain(def.members.iter().map(Stmt::span)),
            ),
            StmtKind::Interface(def) => span_union(
                std::iter::once(def.span)
                    .chain(def.metadata.iter().map(|m| m.span))
                    .chain(def.members.iter().map(|m| match m {
                        crate::as3::ast::InterfaceMember::Method { name_span, .. } => {
                            name_span.unwrap_or_default()
                        }
                        crate::as3::ast::InterfaceMember::Init(stmts) => {
                            span_union(stmts.iter().map(Stmt::span))
                        }
                    })),
            ),
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => span_union(
                std::iter::once(cond.span)
                    .chain(std::iter::once(then_branch.span()))
                    .chain(else_branch.iter().map(|b| b.span())),
            ),
            StmtKind::While { cond, body } => span_union([cond.span, body.span()]),
            StmtKind::DoWhile { body, cond } => span_union([body.span(), cond.span]),
            StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                let init_span = match init {
                    Some(ForInit::Var(def)) => span_union(
                        std::iter::once(def.span).chain(def.metadata.iter().map(|m| m.span)),
                    ),
                    Some(ForInit::Expr(expr)) => expr.span,
                    None => Span::default(),
                };
                span_union(
                    [init_span, body.span()]
                        .into_iter()
                        .chain(cond.iter().map(|e| e.span))
                        .chain(step.iter().map(|e| e.span)),
                )
            }
            StmtKind::ForIn {
                binding,
                target,
                body,
                ..
            } => {
                let bind_span = match binding {
                    ForInBinding::Var(def) => span_union(
                        std::iter::once(def.span).chain(def.metadata.iter().map(|m| m.span)),
                    ),
                    ForInBinding::Expr(expr) => expr.span,
                };
                span_union([bind_span, target.span, body.span()])
            }
            StmtKind::Switch { scrutinee, cases } => {
                span_union(std::iter::once(scrutinee.span).chain(cases.iter().map(Case::span)))
            }
            StmtKind::Try {
                body,
                catches,
                finally,
            } => span_union(
                std::iter::once(body.span())
                    .chain(catches.iter().map(Catch::span))
                    .chain(finally.iter().map(|b| b.span())),
            ),
            StmtKind::Return { expr, span } => {
                span_union(std::iter::once(*span).chain(expr.iter().map(|e| e.span)))
            }
            StmtKind::Break { span, .. }
            | StmtKind::Continue { span, .. }
            | StmtKind::UseNamespace { span, .. } => *span,
            StmtKind::Labeled { body, .. } => body.span(),
            StmtKind::Import(import) => import.span,
            StmtKind::SuperCall { args, span } => {
                span_union(std::iter::once(*span).chain(args.iter().map(|a| a.span)))
            }
            StmtKind::With { target, body } => span_union([target.span, body.span()]),
            StmtKind::NamespaceDef {
                name_span,
                value,
                span,
                ..
            } => span_union(
                std::iter::once(*span)
                    .chain(*name_span)
                    .chain(value.iter().map(|e| e.span)),
            ),
        }
    }
}

/// Union span over `spans`, ignoring zero-line (synthetic) spans:
/// first valid span's start through the furthest valid end. The
/// zero span when no valid span participates.
fn span_union<I: IntoIterator<Item = Span>>(spans: I) -> Span {
    let mut first: Option<Span> = None;
    let mut end = 0_usize;
    for span in spans {
        if span.line == 0 {
            continue;
        }
        if first.is_none_or(|f| span.offset < f.offset) {
            first = Some(span);
        }
        end = end.max(span.end());
    }
    match first {
        None => Span::default(),
        Some(start) => Span {
            offset: start.offset,
            len: end - start.offset,
            line: start.line,
            column: start.column,
        },
    }
}

impl Case {
    /// Derived span: the `case` value through the last body
    /// statement (the `case`/`default` keyword span is not stored).
    #[must_use]
    pub fn span(&self) -> Span {
        span_union(
            self.value
                .iter()
                .map(|e| e.span)
                .chain(self.body.iter().map(Stmt::span)),
        )
    }
}

impl Catch {
    /// Derived span: the parameter name through the body end (the
    /// `catch` keyword span is not stored).
    #[must_use]
    pub fn span(&self) -> Span {
        span_union([self.param.span, self.body.span()])
    }
}
