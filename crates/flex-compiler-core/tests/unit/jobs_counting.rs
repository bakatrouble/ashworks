//! Shared counting sub-compiler wrapper for the jobs_* tests:
//! delegates every `SubCompiler` method to a real adapter and
//! counts batch-hook invocations per hook.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use flex_compiler_core::{
    CompilationUnit, CompileError as CE, CompilerSlot, Source, SubCompiler, SymbolTable,
};

#[derive(Default)]
pub(crate) struct Counters {
    pub(crate) pre: AtomicUsize,
    pub(crate) parse1_prep: AtomicUsize,
    pub(crate) parse1_payload: AtomicUsize,
    pub(crate) parse2: AtomicUsize,
    pub(crate) analyze: AtomicUsize,
    pub(crate) post: AtomicUsize,
    pub(crate) prepare: AtomicUsize,
}

pub(crate) struct Counting {
    pub(crate) inner: Box<dyn SubCompiler + Send + Sync>,
    pub(crate) counts: Arc<Counters>,
}

impl SubCompiler for Counting {
    fn name(&self) -> &str {
        self.inner.name()
    }
    fn slot(&self) -> CompilerSlot {
        self.inner.slot()
    }
    fn is_supported(&self, m: &str) -> bool {
        self.inner.is_supported(m)
    }
    fn preprocess(&self, s: &Source) -> Result<(), CE> {
        self.inner.preprocess(s)
    }
    fn preprocess_batch(&self, s: &[&Source], j: usize) -> Option<Vec<Result<(), CE>>> {
        self.counts.pre.fetch_add(1, Ordering::SeqCst);
        self.inner.preprocess_batch(s, j)
    }
    fn parse1(&self, s: &Source, u: &mut CompilationUnit, t: &mut SymbolTable) -> Result<(), CE> {
        self.inner.parse1(s, u, t)
    }
    fn supports_parse1_two_phase(&self) -> bool {
        self.inner.supports_parse1_two_phase()
    }
    fn parse1_prepare_batch(
        &self,
        i: &mut [(&Source, &mut CompilationUnit)],
        t: &SymbolTable,
        j: usize,
    ) -> Option<Vec<Result<Option<Box<dyn std::any::Any + Send>>, CE>>> {
        self.counts.parse1_prep.fetch_add(1, Ordering::SeqCst);
        let results = self.inner.parse1_prepare_batch(i, t, j);
        if let Some(rs) = &results {
            let payloads = rs.iter().filter(|r| matches!(r, Ok(Some(_)))).count();
            self.counts
                .parse1_payload
                .fetch_add(payloads, Ordering::SeqCst);
        }
        results
    }
    fn parse1_tail(
        &self,
        s: &Source,
        u: &mut CompilationUnit,
        t: &mut SymbolTable,
        payload: Option<Box<dyn std::any::Any + Send>>,
    ) -> Result<(), CE> {
        self.inner.parse1_tail(s, u, t, payload)
    }
    fn parse2(&self, s: &Source, u: &mut CompilationUnit) -> Result<(), CE> {
        self.inner.parse2(s, u)
    }
    fn parse2_batch(
        &self,
        i: &mut [(&Source, &mut CompilationUnit)],
        j: usize,
    ) -> Option<Vec<Result<(), CE>>> {
        self.counts.parse2.fetch_add(1, Ordering::SeqCst);
        self.inner.parse2_batch(i, j)
    }
    fn analyze(
        &self,
        s: &Source,
        p: u8,
        u: &mut CompilationUnit,
        t: &mut SymbolTable,
    ) -> Result<(), CE> {
        self.inner.analyze(s, p, u, t)
    }
    fn analyze_batch(
        &self,
        i: &mut [(&Source, &mut CompilationUnit)],
        p: u8,
        t: &SymbolTable,
        j: usize,
    ) -> Option<Vec<Result<(), CE>>> {
        self.counts.analyze.fetch_add(1, Ordering::SeqCst);
        self.inner.analyze_batch(i, p, t, j)
    }
    fn postprocess_batch(
        &self,
        i: &mut [(&Source, &mut CompilationUnit)],
        j: usize,
    ) -> Option<Vec<Result<(), CE>>> {
        self.counts.post.fetch_add(1, Ordering::SeqCst);
        self.inner.postprocess_batch(i, j)
    }
    fn supports_generate_batch(&self) -> bool {
        self.inner.supports_generate_batch()
    }
    fn generate_prepare_batch(
        &self,
        i: &[(&Source, &CompilationUnit)],
        t: &SymbolTable,
        j: usize,
    ) -> Option<Vec<Result<flex_compiler_core::adapters::asc_lower::PreparedGenerate, CE>>> {
        self.counts.prepare.fetch_add(1, Ordering::SeqCst);
        self.inner.generate_prepare_batch(i, t, j)
    }
    fn generate_emit_batch(
        &self,
        i: &mut [(&Source, &mut CompilationUnit)],
        p: &mut [Option<flex_compiler_core::adapters::asc_lower::PreparedGenerate>],
        t: &SymbolTable,
        j: usize,
    ) -> Option<Vec<Result<(), CE>>> {
        self.inner.generate_emit_batch(i, p, t, j)
    }
    fn generate_emit(
        &self,
        s: &Source,
        u: &mut CompilationUnit,
        p: flex_compiler_core::adapters::asc_lower::PreparedGenerate,
        t: &SymbolTable,
    ) -> Result<(), CE> {
        self.inner.generate_emit(s, u, p, t)
    }
    fn generate(&self, s: &Source, u: &mut CompilationUnit, t: &mut SymbolTable) -> Result<(), CE> {
        self.inner.generate(s, u, t)
    }
    fn postprocess(&self, s: &Source, u: &mut CompilationUnit) -> Result<(), CE> {
        self.inner.postprocess(s, u)
    }
}
