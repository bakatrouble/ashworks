//! Semantics: source-provider entry point (FLEX-332).
//!
//! `Resolver::add_source` takes a parsed tree; embedders and
//! tests that start from source *text* stage that text behind
//! the shared two-method `flex_source::SourceProvider` seam
//! (in-memory map, filesystem roots, an editor document store)
//! and load through [`Resolver::add_source_from_provider`].

use super::core::Resolver;
use asc_parser::ast::Program;
use flex_source::SourceProvider;

impl Resolver {
    /// Load `path` through `provider`, parse it, and add it as one
    /// compilation unit (the FLEX-332 source seam: tests and
    /// embedders such as `flex-lsp` stage sources behind a
    /// [`SourceProvider`] instead of reading files by hand).
    ///
    /// Returns `Ok(Some(program))` when the unit was added — the
    /// parsed tree, before `add_source`'s retained numbered
    /// clone, for callers that keep parsed trees beside the
    /// resolver. Returns `Ok(None)` when the loaded text fails
    /// to parse (nothing is added), mirroring the skip-on-parse-
    /// failure shape of the `flex-lsp` document builder.
    ///
    /// # Errors
    /// Propagates the provider's `load` error (missing or
    /// unreadable source); the resolver is unchanged in that case.
    pub fn add_source_from_provider<P: SourceProvider + ?Sized>(
        &mut self,
        provider: &P,
        path: &str,
    ) -> Result<Option<Program>, std::io::Error> {
        let text = provider.load(path)?;
        match asc_parser::parser::parse_all(&text) {
            Ok(program) => {
                self.add_source(path, &program);
                Ok(Some(program))
            }
            Err(_) => Ok(None),
        }
    }
}
