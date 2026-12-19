//! Batch2 two-phase `parse1` phase-A halves (slice 11
//! rung b, FLEX-1): the FXG/i18n/SWC `parse1`s never read
//! the symbol table (slice-11 audit), so phase A is the
//! whole `parse1` run against a throwaway empty table and
//! carries no payload; the default no-op `parse1_tail`
//! then leaves replay to the driver's scoped
//! registration/promotion. Payload-carrying adapters
//! (slice 12 rung a) implement their halves in their own
//! adapter modules.

use super::{FxgAdapter, I18nAdapter, SwcAdapter};
use flex_resolve::{CompilationUnit, CompileError, Source, SubCompiler, SymbolTable};

type PrepareResults = Vec<flex_resolve::api::Parse1Prepared>;

fn no_payload(results: Vec<Result<(), CompileError>>) -> PrepareResults {
    results.into_iter().map(|r| r.map(|()| None)).collect()
}

impl SwcAdapter {
    pub(super) fn two_phase_parse1_prepare(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &SymbolTable,
        jobs: usize,
    ) -> PrepareResults {
        no_payload(flex_resolve::pool::rayon_batch_mut(items, jobs, |item| {
            let mut scratch = SymbolTable::default();
            self.parse1(item.0, item.1, &mut scratch)
        }))
    }
}

impl FxgAdapter {
    pub(super) fn two_phase_parse1_prepare(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &SymbolTable,
        jobs: usize,
    ) -> PrepareResults {
        no_payload(flex_resolve::pool::rayon_batch_mut(items, jobs, |item| {
            let mut scratch = SymbolTable::default();
            self.parse1(item.0, item.1, &mut scratch)
        }))
    }
}

impl I18nAdapter {
    pub(super) fn two_phase_parse1_prepare(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &SymbolTable,
        jobs: usize,
    ) -> PrepareResults {
        no_payload(flex_resolve::pool::rayon_batch_mut(items, jobs, |item| {
            let mut scratch = SymbolTable::default();
            self.parse1(item.0, item.1, &mut scratch)
        }))
    }
}
