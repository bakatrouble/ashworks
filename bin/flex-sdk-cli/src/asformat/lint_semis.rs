//! `missing-semicolon` (FLEX-21 follow-up 8): Royale's
//! rule flags every *implicit* semicolon token its parser
//! inserts (`MissingSemicolonRule`: token visitor firing
//! on `isImplicit()` semicolons, message "Semicolon is
//! required"). The port parser inserts none, so the
//! check reconstructs insertion sites from the AST +
//! token stream, mirroring the Royale grammar exactly
//! (`ASParser.g` `matchOptionalSemicolon()` sites +
//! `BaseASParser` restricted-production helpers +
//! `RepairingTokenBuffer` insertion, all `develop`):
//!
//! - Sites: expression, variable, return, throw,
//!   break/continue, do-while, super-call, and
//!   default-xml-namespace statements; import, namespace
//!   definition, `use namespace`, and body-less function
//!   declarations (interface/native signatures).
//! - At a site, an explicit `;` token right after the
//!   statement's last token passes; anything else (next
//!   statement's first token, `}`, or EOF) is where
//!   Royale inserts the virtual semicolon — flagged at
//!   the last token's end (Royale's inserted-token
//!   position). No dedupe pass exists or is needed:
//!   the walker visits each statement node once and each
//!   site arm dispatches exactly one check, so positions
//!   cannot repeat (the throw-restricted check fires at
//!   the keyword end, strictly before the expression-end
//!   check; do-while dispatches a single check).
//! - Restricted productions mirror the AST the port
//!   parser already builds: `return`/`break`/`continue`
//!   followed by a newline split into an empty statement
//!   (flagged at the keyword end) plus a separate
//!   statement; postfix `++`/`--` after a newline never
//!   reaches lint (the port parser rejects it — the
//!   parse gate refuses the file, a documented bound).
//!   `throw` is the exception: the port parser accepts a
//!   newline before the thrown expression, so the
//!   restricted insertion after the `throw` keyword is
//!   flagged separately (Royale inserts there too).
//! - Never flagged: for-header init/step variables and
//!   separators (Royale disables insertion inside the
//!   for parens), for-in bindings, catch parameters.

use crate::asformat::lint::RuleId;
use crate::asformat::lint_ast::{AstLinter, Ctx};
use crate::asformat::lint_checks;
use crate::asformat::lint_checks::push_diag;
use crate::asformat::trivia::{Segment, split_gap};
use asc_frontend::ast::{Expr, FunctionSig, VarDef};
use asc_frontend::lexer::{Span, TokenKind};

impl AstLinter<'_> {
    /// Core site check: fire iff the token after the
    /// statement's last token is not an explicit `;`.
    /// `end_offset` approximates the statement end (spans
    /// may overshoot to the next token); the statement's
    /// last token is the last token starting before it.
    pub(crate) fn check_stmt_end(&mut self, end_offset: usize) {
        let idx = self.toks.partition_point(|t| t.span.offset < end_offset);
        let Some(last) = idx.checked_sub(1).and_then(|i| self.toks.get(i)) else {
            return;
        };
        if matches!(last.kind, TokenKind::Semi) {
            if let Some(sink) = &mut self.semi_explicit {
                sink.push(last.span.offset);
            }
            return;
        }
        if self
            .toks
            .get(idx)
            .is_some_and(|next| matches!(next.kind, TokenKind::Semi))
        {
            if let Some(sink) = &mut self.semi_explicit {
                sink.push(self.toks[idx].span.offset);
            }
            return;
        }
        if let Some(sink) = &mut self.semi_missing {
            sink.push(last.span.end());
        }
        let span = span_at(self.src, last.span.end(), 0);
        push_diag(
            self.opts,
            self.out,
            self.suppressions,
            RuleId::MissingSemicolon,
            span,
            span.offset,
            "Semicolon is required".to_string(),
        );
    }

    /// Variable-definition site end: the last binding's
    /// initializer/type/name end (`VarDef.span` itself is
    /// only the `var` keyword).
    pub(crate) fn check_var_end(&mut self, def: &VarDef) {
        let end = def.bindings.last().map_or(0, |binding| {
            binding.init.as_ref().map_or_else(
                || {
                    binding
                        .ty
                        .as_ref()
                        .map_or(binding.span.end(), |ty| ty.span.end())
                },
                |init| init.span.end(),
            )
        });
        if end > 0 {
            self.check_stmt_end(end);
        }
    }

    /// `throw` restricted production: a newline between
    /// the keyword and the expression inserts a virtual
    /// semicolon after the keyword in Royale.
    pub(crate) fn check_throw_restricted(&mut self, expr: &Expr) {
        let next_idx = self
            .toks
            .partition_point(|t| t.span.offset < expr.span.offset);
        let (kw, first) = (
            next_idx.checked_sub(1).and_then(|i| self.toks.get(i)),
            self.toks.get(next_idx),
        );
        let (Some(kw), Some(first)) = (kw, first) else {
            return;
        };
        if matches!(kw.kind, TokenKind::KwThrow) && first.span.line > kw.span.line {
            if let Some(sink) = &mut self.semi_missing {
                sink.push(kw.span.end());
            }
            let span = span_at(self.src, kw.span.end(), 0);
            push_diag(
                self.opts,
                self.out,
                self.suppressions,
                RuleId::MissingSemicolon,
                span,
                span.offset,
                "Semicolon is required".to_string(),
            );
        }
    }

    /// Break/continue site end: the label identifier when
    /// present (the AST span is only the keyword end),
    /// else the keyword end.
    pub(crate) fn check_flow_end(&mut self, kw_end: usize, label: Option<&str>) {
        let mut end = kw_end;
        if let Some(label) = label
            && let Some(tok) = self.toks.iter().find(|tok| {
                tok.span.offset >= kw_end
                    && matches!(&tok.kind, TokenKind::Ident(name) if name == label)
            })
        {
            end = tok.span.end();
        }
        self.check_stmt_end(end);
    }

    /// Import site: scan the dotted path at token level
    /// from the `import` keyword (`Ident (. (Ident | *))*`).
    pub(crate) fn check_import_end(&mut self, first_segment_offset: usize) {
        let kw_idx = self
            .toks
            .partition_point(|t| t.span.offset < first_segment_offset);
        let Some(mut idx) = kw_idx.checked_sub(1) else {
            return;
        };
        if !matches!(self.toks[idx].kind, TokenKind::KwImport) {
            // Fall back to the first segment itself.
            idx = kw_idx;
        }
        let mut end = 0;
        while let Some(tok) = self.toks.get(idx) {
            match &tok.kind {
                TokenKind::KwImport | TokenKind::Dot | TokenKind::Star | TokenKind::Ident(_) => {
                    end = tok.span.end();
                    idx += 1;
                }
                _ => break,
            }
        }
        if end > 0 {
            self.check_stmt_end(end);
        }
    }

    /// Do-while site end: the `while (…)` closing paren
    /// (the condition's own span excludes the parens
    /// unless it is itself a parenthesized expression).
    pub(crate) fn check_do_while_end(&mut self, cond: &Expr) {
        if matches!(cond.kind, asc_frontend::ast::ExprKind::Paren(_)) {
            self.check_stmt_end(cond.span.end());
            return;
        }
        let prev_idx = self
            .toks
            .partition_point(|t| t.span.offset < cond.span.offset);
        if let Some(open) = prev_idx
            .checked_sub(1)
            .and_then(|i| self.toks.get(i))
            .filter(|tok| matches!(tok.kind, TokenKind::LParen))
            .map(|tok| tok.span.offset)
            && let Some(end) = self.matching_paren_end(open)
        {
            self.check_stmt_end(end);
        }
    }

    /// Body-less function signature site (interface
    /// methods, native declarations): the return-type end,
    /// or the parameter list's closing paren.
    pub(crate) fn check_sig_end(&mut self, sig: &FunctionSig, scan_from: usize) {
        if let Some(return_type) = &sig.return_type {
            self.check_stmt_end(return_type.span.end());
            return;
        }
        if let Some(end) = self.matching_paren_end(scan_from) {
            self.check_stmt_end(end);
        }
    }

    /// End offset of the `)` matching the first `(` at or
    /// after `from` (depth-counted over the token stream).
    pub(crate) fn matching_paren_end(&self, from: usize) -> Option<usize> {
        let start = self.toks.partition_point(|t| t.span.offset < from);
        let mut depth = 0usize;
        for tok in &self.toks[start..] {
            match tok.kind {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(tok.span.end());
                    }
                }
                TokenKind::Eof => return None,
                _ => {}
            }
        }
        None
    }
    /// Consume the next token-adjacent empty brace pair when
    /// it is the pair opening at `open` (body-brace alignment
    /// for class/interface/package/function bodies, whose
    /// pairs must not be mistaken for nested blocks).
    pub(crate) fn consume_pair(&mut self, open: Span) {
        if self.empty_braces.get(self.brace_cursor).map(|(s, _)| *s) == Some(open) {
            self.brace_cursor += 1;
        }
    }

    /// First `{` token at or after `offset`.
    pub(crate) fn first_open_brace_from(&self, offset: usize) -> Option<Span> {
        self.toks
            .iter()
            .find(|tok| matches!(tok.kind, TokenKind::LBrace) && tok.span.offset >= offset)
            .map(|tok| tok.span)
    }

    fn open_brace_for_close(&self, close: Span) -> Option<Span> {
        self.brace_match.get(&close.offset).copied()
    }

    fn has_comment_between(&self, start: usize, end: usize) -> bool {
        split_gap(&self.src[start..end]).map_or(true, |segs| {
            segs.iter()
                .any(|s| matches!(s, Segment::LineComment(_) | Segment::BlockComment(_)))
        })
    }

    /// `empty-function-body`: consume this function's body
    /// brace pair (alignment), then flag when `flag` (a
    /// non-constructor definition) and no comment sits inside.
    pub(crate) fn note_empty_function_body(
        &mut self,
        def: &asc_frontend::ast::FunctionDef,
        flag: bool,
    ) {
        let (Some(close), Some(open)) = (
            def.close_span,
            def.close_span.and_then(|c| self.open_brace_for_close(c)),
        ) else {
            return;
        };
        let commented = self.has_comment_between(open.end(), close.offset);
        self.consume_pair(open);
        if flag && !commented {
            lint_checks::push_diag(
                self.opts,
                self.out,
                self.suppressions,
                RuleId::EmptyFunctionBody,
                open,
                def.span.offset,
                "Function body must not be empty".to_string(),
            );
        }
    }

    /// `empty-nested-block`: consume the next empty brace
    /// pair (alignment), then flag when the block's parent
    /// is not a package/type/function body (`ctx.exempt`)
    /// and no comment sits inside.
    pub(crate) fn note_empty_block(&mut self, ctx: Ctx) {
        let Some((open, close_offset)) = self.empty_braces.get(self.brace_cursor).copied() else {
            return;
        };
        self.brace_cursor += 1;
        if !ctx.exempt && !self.has_comment_between(open.end(), close_offset) {
            lint_checks::push_diag(
                self.opts,
                self.out,
                self.suppressions,
                RuleId::EmptyNestedBlock,
                open,
                open.offset,
                "Block must not be empty".to_string(),
            );
        }
    }
}

/// Formatter entry point (FU16): compute the grammar
/// sites' missing-semicolon insertion offsets and
/// explicit-semicolon offsets by walking the AST with
/// recording sinks (diagnostics produced en route are
/// discarded; sinks record unconditionally).
pub(crate) fn semicolon_sites(
    program: &asc_frontend::ast::Program,
    toks: &[asc_frontend::lexer::Token],
    src: &str,
) -> (Vec<usize>, Vec<usize>) {
    let comments = crate::asformat::lint_comments::comments_in(src, toks);
    let suppressions = crate::asformat::lint_suppress::Suppressions::from_source(src, toks);
    let opts = crate::asformat::lint::LintOptions::only(&[
        crate::asformat::lint::RuleId::MissingSemicolon,
    ]);
    let mut missing = Vec::new();
    let mut explicit = Vec::new();
    let mut scratch = Vec::new();
    crate::asformat::lint_ast::lint_ast(
        program,
        toks,
        src,
        comments,
        &opts,
        &suppressions,
        crate::asformat::lint_ast::LintSinks {
            out: &mut scratch,
            semi: Some((&mut missing, &mut explicit)),
        },
    );
    (missing, explicit)
}

fn span_at(src: &str, offset: usize, len: usize) -> Span {
    let line_start = src[..offset.min(src.len())]
        .rfind('\n')
        .map_or(0, |at| at + 1);
    let upto = &src[..offset.min(src.len())];
    Span {
        offset,
        len,
        line: u32::try_from(upto.matches('\n').count() + 1).unwrap_or(u32::MAX),
        column: u32::try_from(offset - line_start + 1).unwrap_or(u32::MAX),
    }
}
