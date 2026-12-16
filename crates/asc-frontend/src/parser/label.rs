//! Labeled-statement label detection (Java
//! `parseLabeledOrExpressionStatement`, `Parser.java:3476-3493`): a
//! colon after a non-identifier expression list is
//! `kError_Parser_LabelIsNotIdentifier`; the substatement then
//! parses as the labeled body. Single-identifier labels are taken
//! earlier by `parse_stmt`'s label pre-check.

use super::{PResult, Parser};
use crate::ast::{Expr, ExprKind, Stmt};
use crate::lexer::TokenKind;

impl Parser {
    /// If the just-parsed expression `e` was parsed with no recorded
    /// errors (`err_mark` is the error count before its parse) and a
    /// `:` follows, this is a label attempt on a non-label head:
    /// record the Label error (or return it in `parse` mode), consume
    /// the colon, and parse the substatement as the labeled body.
    /// The stored label text is empty — the tree only survives on
    /// error-free parses, which never reach this branch.
    pub(crate) fn try_label_stmt(&mut self, e: &Expr, err_mark: usize) -> PResult<Option<Stmt>> {
        if !matches!(self.peek_kind(), TokenKind::Colon)
            || self.errors.len() != err_mark
            || matches!(e.kind, ExprKind::Ident(_))
        {
            return Ok(None);
        }
        let error = self.err("Label must be a simple identifier.");
        if !self.recover {
            return Err(error);
        }
        self.errors.push(error);
        self.bump(); // `:`
        let body = Box::new(self.parse_stmt_or_decl()?);
        Ok(Some(Stmt::Labeled {
            label: String::new(),
            body,
        }))
    }
}
