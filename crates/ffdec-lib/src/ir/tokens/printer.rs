// SPDX-License-Identifier: LGPL-3.0-or-later
//! The dialect-generic IR printer: every expression/statement
//! printer is a method returning `Tokens` of the dialect `S`.

use std::marker::PhantomData;

use super::super::names::PrintCtx;
use super::syntax::{Syntax, Toks};

/// Prints IR nodes as `Tokens<S>`.
pub struct Printer<'a, S: Syntax> {
    pub(super) ctx: &'a PrintCtx,
    dialect: PhantomData<fn() -> S>,
}

impl<'a, S: Syntax> Printer<'a, S> {
    /// A printer over the naming context `ctx`.
    #[must_use]
    pub fn new(ctx: &'a PrintCtx) -> Self {
        Self {
            ctx,
            dialect: PhantomData,
        }
    }

    /// `inner` in parentheses when `wrap`, else unchanged.
    pub(super) fn group_if(wrap: bool, inner: Toks<S>) -> Toks<S> {
        if wrap { S::group(&inner) } else { inner }
    }
}
