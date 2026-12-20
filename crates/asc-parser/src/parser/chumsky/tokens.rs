//! Token-stream plumbing for the chumsky: kind matchers over the
//! hand-rolled lexer's tokens, insert-token recovery (`expect_insert`,
//! statement terminators), lookahead, and index-to-span mapping.
//!
//! The lexer is reused unchanged (tokens incl. `newline_before` for ASI).

use super::error::SpikeError;
use crate::lexer::{Span, Token, TokenKind};
use chumsky::input::{Checkpoint, Cursor};
use chumsky::inspector::Inspector;
use chumsky::prelude::*;
use chumsky::{Boxed, extra};
use std::mem::Discriminant;
use std::ops::Deref;

pub(crate) use super::tokens_ctx::Ctx;

/// Enclosing-block kind for attribute validation (mirrors Java's
/// `block_kind_stack`; `parseBlock` pushes nothing, so a bare `{…}`
/// keeps the outer kind). `None` is the top level (`EMPTY_TOKEN`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockKind {
    Package,
    Class,
    Interface,
    Function,
}

/// Maximum live parser recursion (expression nesting, blocks, prefix
/// unary chains, type nesting). Decompiled lookupswitches emit
/// nested-if chains where each level costs several recursion units,
/// and real bodies reached the old 76 cap; the budget is now a
/// deliberately generous 1024, matched by a 64 MiB parser worker
/// stack (`driver::on_worker`) and the `stmt_depth` block bound in
/// `guard.rs`. The guard stays hard: inputs past it produce the
/// clean `input nested too deeply` error instead of a stack
/// overflow. `MAX_AST_DEPTH` still bounds accepted AST size.
pub(crate) const MAX_PARSE_DEPTH: u32 = 1024;
/// Maximum steps in one iterative chain (postfix `.a.b…`, binary
/// `a+b+…`): bounds left-deep AST spines so dropping or walking the
/// tree cannot overflow either.
pub(crate) const MAX_CHAIN_STEPS: u32 = 256;
/// Maximum total AST depth accepted after a successful parse
/// (iterative check in `depth::check_ast_depth`); protects recursive
/// semantic/emitter walkers and derived `Drop`/`Clone` on the tree.
pub(crate) const MAX_AST_DEPTH: u32 = 512;

/// A token from the input stream (borrowed) or the injected-token stack
/// (owned synthetic token from `>` splitting).
#[derive(Clone, Debug)]
pub(crate) enum Tok<'a> {
    Ref(&'a Token),
    Owned(Token),
}

impl Deref for Tok<'_> {
    type Target = Token;

    fn deref(&self) -> &Token {
        match self {
            Self::Ref(tok) => tok,
            Self::Owned(tok) => tok,
        }
    }
}

struct StackNode<T> {
    value: T,
    prev: Option<usize>,
}

/// Persistent stack: checkpoints copy only the top-node index, so parser
/// state rollback needs no heap allocation and keeps overwritten values.
pub(crate) struct RollbackStack<T> {
    nodes: Vec<StackNode<T>>,
    top: Option<usize>,
}

impl<T> Default for RollbackStack<T> {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            top: None,
        }
    }
}

impl<T: Clone> RollbackStack<T> {
    pub(crate) fn last(&self) -> Option<&T> {
        self.top.map(|idx| &self.nodes[idx].value)
    }

    pub(crate) fn push(&mut self, value: T) {
        let prev = self.top;
        self.nodes.push(StackNode { value, prev });
        self.top = Some(self.nodes.len() - 1);
    }

    pub(crate) fn pop(&mut self) -> Option<T> {
        let idx = self.top?;
        self.top = self.nodes[idx].prev;
        Some(self.nodes[idx].value.clone())
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.top.is_none()
    }
}

/// Mutable parser state: pending-token stack (`>>`/`>=` splits),
/// block-kind stack for `check_attr`, and live recursion depth.
#[derive(Default)]
pub(crate) struct SpikeState {
    pub(crate) pending: RollbackStack<Token>,
    pub(crate) blocks: RollbackStack<crate::parser::chumsky::tokens::BlockKind>,
    pub(crate) depth: u32,
    pub(crate) stmt_depth: u32,
    pub(crate) has_attrs: bool,
    pub(crate) array_depth: u32,
    pub(crate) type_arg_depth: u32, // inside `.<…>` type arguments
    /// Depth-limit failure counter incl. rewound ones; committed callers report it.
    pub(crate) depth_trips: usize,
    pub(crate) depth_trip_at: usize,
    pub(crate) depth_aborting: bool,
    pub(crate) recovered_error: bool,
    /// Per-parse token stream for span lookups; kept out of cached parsers.
    pub(crate) ctx: Option<Ctx>,
    pub(crate) defines: crate::parser::define_parse::DefineSet, // evaluated -define values
    pub(crate) extra_config_ns: Vec<ash_ids::Symbol>, // in-source `config namespace` names
    pub(crate) config_errors: RollbackStack<SpikeError>, // undefined CONFIG::name reads
}

#[expect(
    clippy::expect_used,
    reason = "every parse sets SpikeState::ctx before running the grammar"
)]
#[must_use]
pub(crate) fn state_ctx(state: &SpikeState) -> &Ctx {
    state.ctx.as_ref().expect("parse context set")
}

#[derive(Clone, Copy)]
pub(crate) struct StateCheckpoint {
    pending_top: Option<usize>,
    blocks_top: Option<usize>,
    config_errors_top: Option<usize>,
    depth: u32,
    stmt_depth: u32,
    has_attrs: bool,
    array_depth: u32,
    recovered_error: bool,
}

impl<'src, I: Input<'src>> Inspector<'src, I> for SpikeState {
    type Checkpoint = StateCheckpoint;

    fn on_token(&mut self, _token: &I::Token) {}

    fn on_save<'parse>(&self, _cursor: &Cursor<'src, 'parse, I>) -> Self::Checkpoint {
        StateCheckpoint {
            pending_top: self.pending.top,
            blocks_top: self.blocks.top,
            config_errors_top: self.config_errors.top,
            depth: self.depth,
            stmt_depth: self.stmt_depth,
            has_attrs: self.has_attrs,
            array_depth: self.array_depth,
            recovered_error: self.recovered_error,
        }
    }

    fn on_rewind<'parse>(&mut self, marker: &Checkpoint<'src, 'parse, I, Self::Checkpoint>) {
        let cp = marker.inspector();
        self.pending.top = cp.pending_top;
        self.blocks.top = cp.blocks_top;
        self.config_errors.top = cp.config_errors_top;
        self.depth = cp.depth;
        self.stmt_depth = cp.stmt_depth;
        self.has_attrs = cp.has_attrs;
        self.array_depth = cp.array_depth;
        self.recovered_error = cp.recovered_error;
    }
}

/// Parser extra carrying [`SpikeState`].
pub(crate) type SpikeExtra = extra::Full<SpikeError, SpikeState, ()>;

/// Boxed parser over the token slice with [`SpikeError`] diagnostics.
/// Boxing every builder boundary keeps grammar helper signatures
/// expressible; performance is irrelevant for a feasibility work.
pub(crate) type BP<'a, O> = Boxed<'a, 'a, &'a [Token], O, SpikeExtra>;

/// Java-style `expecting X before Y.` message (mirrors
/// `Parser::expect` in the hand parser). `src` resolves span-carried
/// literal payloads in `found`.
#[must_use]
pub(crate) fn expecting_message(expected: &'static str, found: &TokenKind, src: &str) -> String {
    format!(
        "Syntax error: expecting {expected} before {}.",
        found.reference_found(src)
    )
}

/// Format an `expected`/`found` list given the found text.
#[must_use]
pub(crate) fn format_expected_found(names: &[String], found_text: &str) -> String {
    match names {
        [] => format!("Syntax error: {found_text} is unexpected."),
        [only] => format!("Syntax error: expecting {only} before {found_text}."),
        many => format!(
            "Syntax error: expecting {} before {found_text}.",
            many.join(" or ")
        ),
    }
}

/// Token at `idx`, clamped to the trailing `Eof`.
#[must_use]
pub(crate) fn tok_at(ctx: &Ctx, idx: usize) -> &Token {
    &ctx[idx.min(ctx.len() - 1)]
}

/// Span that starts at `start` and ends where token index `end_idx`
/// begins (mirrors the hand parser's `span_thru` over its peek token).
#[must_use]
pub(crate) fn thru(ctx: &Ctx, start: Span, end_idx: usize) -> Span {
    let end = tok_at(ctx, end_idx).span.offset;
    Span {
        offset: start.offset,
        len: end.saturating_sub(start.offset),
        line: start.line,
        column: start.column,
    }
}

/// `thru` using the per-parse context from `MapExtra`, computing the end
/// span before borrowing the state to avoid a double mutable borrow.
pub(crate) fn thru_extra<'src>(
    extra: &mut chumsky::input::MapExtra<'src, '_, &'src [Token], SpikeExtra>,
    start: Span,
) -> Span {
    let end = extra.span().end;
    let ctx = state_ctx(extra.state());
    thru(ctx, start, end)
}

/// Discriminant of a token kind (the hand parser's `at()` test).
#[must_use]
pub(crate) fn discrim(kind: &TokenKind) -> Discriminant<TokenKind> {
    std::mem::discriminant(kind)
}

/// Match one token by predicate without cloning input tokens.
/// Pending tokens are checked first, mirroring production `peek`.
pub(crate) fn token_if<'a>(
    expected: &'static str,
    pred: impl Fn(&Token) -> bool + Clone + 'a,
) -> impl Parser<'a, &'a [Token], Tok<'a>, SpikeExtra> + Clone + 'a {
    custom::<_, &[Token], Tok<'a>, SpikeExtra>(move |inp| {
        if inp.state().pending.last().is_some() {
            let cursor = inp.cursor();
            let span = inp.span_since(&cursor);
            let src = state_ctx(inp.state()).src.clone();
            let state = &mut *inp.state();
            if let Some(front) = state.pending.last() {
                if !pred(front) {
                    let message = expecting_message(expected, &front.kind, &src);
                    return Err(SpikeError::text(span, message));
                }
                return match state.pending.pop() {
                    Some(tok) => Ok(Tok::Owned(tok)),
                    None => Err(SpikeError::expecting(span, expected)),
                };
            }
        }
        if let Some(tok) = inp.peek_ref()
            && pred(tok)
        {
            let _ = inp.next_ref();
            return Ok(Tok::Ref(tok));
        }
        let cursor = inp.cursor();
        let span = inp.span_since(&cursor);
        Err(SpikeError::expecting(span, expected))
    })
}

/// Inspect the next token (pending stack first) without consuming it.
pub(crate) fn peek_map<'a, R>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
    f: impl FnOnce(&Token) -> R,
) -> Option<R> {
    if inp.state().pending.last().is_some() {
        inp.state().pending.last().map(f)
    } else {
        inp.peek_ref().map(f)
    }
}

/// Consume the next token (pending stack first) without cloning payloads.
pub(crate) fn take_next<'a>(inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>) {
    if inp.state().pending.is_empty() {
        let _ = inp.next_ref();
    } else {
        let _ = inp.state().pending.pop();
    }
}

/// Current token index (cursor location).
pub(crate) fn cursor_index<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
) -> usize {
    let cursor = inp.cursor();
    inp.span_since(&cursor).start
}

/// Record a committed chain limit at the current token.
pub(crate) fn chain_depth_error<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
) -> SpikeError {
    let idx = cursor_index(inp);
    let state = inp.state();
    state.depth_trips += 1;
    state.depth_aborting = true;
    state.depth_trip_at = idx;
    SpikeError::text(
        SimpleSpan::from(idx..idx),
        "Syntax error: input nested too deeply.".to_string(),
    )
}

/// Span of the next token without consuming it.
pub(crate) fn peek_span<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
) -> Span {
    if let Some(front) = inp.state().pending.last() {
        return front.span;
    }
    inp.peek_ref().map_or_else(
        || Span {
            offset: 0,
            len: 0,
            line: 0,
            column: 0,
        },
        |tok| tok.span,
    )
}

/// Borrowing `any`: yields a `Tok` without cloning token payloads.
pub(crate) fn any_tok<'a>() -> impl Parser<'a, &'a [Token], Tok<'a>, SpikeExtra> + Clone + 'a {
    any_ref::<_, SpikeExtra>().map(Tok::Ref)
}

/// Match one token kind (any payload), mirroring `Parser::at`.
pub(crate) fn kind_is<'a>(
    exemplar: &TokenKind,
) -> impl Parser<'a, &'a [Token], Tok<'a>, SpikeExtra> + Clone + 'a {
    let want = discrim(exemplar);
    token_if(exemplar.reference_name(), move |t| discrim(&t.kind) == want)
}

pub(crate) use super::gt::gt_close;
pub(crate) use super::guard::{guarded, guarded_stmt};
/// Match an identifier token (declaration name position).
// Statement-level helpers live in `tokens_stmt.rs` and are re-exported
// here so existing `super::tokens::*` paths keep working.
pub(crate) use super::tokens_stmt::*;
