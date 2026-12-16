//! Batch2 two-phase `parse1` phase-A halves (slice 11,
//! FLEX-1 rung b): the FXG/i18n/SWC `parse1`s never read the
//! symbol table (slice-11 audit), so phase A is the whole
//! `parse1` run against a throwaway empty table; the
//! default no-op `parse1_tail` then leaves replay to the
//! driver's scoped registration/promotion.

use super::{FxgAdapter, I18nAdapter, SwcAdapter};
use crate::{CompilationUnit, CompileError, Source, SubCompiler, SymbolTable};

impl SwcAdapter {
    pub(super) fn two_phase_parse1_prepare(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        crate::api::rayon_batch_mut(items, jobs, |item| {
            let mut scratch = SymbolTable::default();
            self.parse1(item.0, item.1, &mut scratch)
        })
    }
}

impl FxgAdapter {
    pub(super) fn two_phase_parse1_prepare(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        crate::api::rayon_batch_mut(items, jobs, |item| {
            let mut scratch = SymbolTable::default();
            self.parse1(item.0, item.1, &mut scratch)
        })
    }
}

impl I18nAdapter {
    pub(super) fn two_phase_parse1_prepare(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        crate::api::rayon_batch_mut(items, jobs, |item| {
            let mut scratch = SymbolTable::default();
            self.parse1(item.0, item.1, &mut scratch)
        })
    }
}
