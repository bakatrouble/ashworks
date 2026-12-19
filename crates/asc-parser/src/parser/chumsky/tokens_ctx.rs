//! Per-file parse context for the Chumsky grammar: token stream
//! plus the owned source span-carried literal payloads resolve
//! against (FLEX-331).

use crate::lexer::Token;
use std::ops::Deref;
use std::sync::Arc;

/// Per-file parse context: the token stream (including the trailing
/// `Eof` token) plus the owned source text the span-carried literal
/// payloads resolve against (FLEX-331). Derefs to the token slice so
/// grammar helpers keep indexing/iterating it as before.
#[derive(Clone)]
pub(crate) struct Ctx {
    pub(crate) tokens: Arc<[Token]>,
    pub(crate) src: Arc<str>,
}

impl Ctx {
    /// Context owning `tokens` and a copy of the lexed `src`.
    pub(crate) fn new(tokens: Vec<Token>, src: &str) -> Self {
        Self {
            tokens: Arc::from(tokens.into_boxed_slice()),
            src: Arc::from(src),
        }
    }

    /// Empty context for building cached grammars (no tokens, no
    /// source; payloads never resolve against it).
    pub(crate) fn empty() -> Self {
        Self {
            tokens: Arc::from(Vec::<Token>::new().into_boxed_slice()),
            src: Arc::from(""),
        }
    }

    /// The owned source text literal payload spans resolve against.
    #[must_use]
    pub(crate) fn source(&self) -> &str {
        &self.src
    }
}

impl Deref for Ctx {
    type Target = [Token];

    fn deref(&self) -> &[Token] {
        &self.tokens
    }
}
