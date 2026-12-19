//! FLEX-253: driver sweeps/steps at every `jobs`
//! run on pool workers, never on the caller
//! (test) thread. The fake records the `ThreadId` of every
//! `parse1` call; batch1's sweep must be one worker for all
//! units, batch2's per-unit steps must all be off-thread.

use std::sync::{Arc, Mutex};
use std::thread::ThreadId;

use flex_compiler_core::{
    CompilationUnit, CompileConfig, CompilerSlot, Driver, NoPreLink, NullBenchmark, Source,
    SubCompiler, SymbolTable, mime,
};

struct ThreadRecorder {
    parse1_threads: Arc<Mutex<Vec<ThreadId>>>,
}

impl SubCompiler for ThreadRecorder {
    fn name(&self) -> &'static str {
        "thread-recorder"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        mime == mime::AS
    }
    fn preprocess(&self, _source: &Source) -> Result<(), flex_compiler_core::CompileError> {
        Ok(())
    }
    fn parse1(
        &self,
        _source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), flex_compiler_core::CompileError> {
        self.parse1_threads
            .lock()
            .unwrap()
            .push(std::thread::current().id());
        unit.defs.add_top_level(flex_ids::QName::parse_any(&format!(
            "QName({})",
            unit.source_name
        )));
        Ok(())
    }
    fn parse2(
        &self,
        _source: &Source,
        _unit: &mut CompilationUnit,
    ) -> Result<(), flex_compiler_core::CompileError> {
        Ok(())
    }
    fn analyze(
        &self,
        _source: &Source,
        _pass: u8,
        _unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), flex_compiler_core::CompileError> {
        Ok(())
    }
    fn generate(
        &self,
        _source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), flex_compiler_core::CompileError> {
        unit.generated.set_bytes(vec![1]);
        Ok(())
    }
    fn postprocess(
        &self,
        _source: &Source,
        _unit: &mut CompilationUnit,
    ) -> Result<(), flex_compiler_core::CompileError> {
        Ok(())
    }
}

fn compile_recording_parse1_threads(conservative: bool) -> Vec<ThreadId> {
    compile_recording_parse1_threads_at_jobs(conservative, 1)
}

fn compile_recording_parse1_threads_at_jobs(conservative: bool, jobs: usize) -> Vec<ThreadId> {
    let threads = Arc::new(Mutex::new(Vec::new()));
    let fake = ThreadRecorder {
        parse1_threads: Arc::clone(&threads),
    };
    let config = CompileConfig {
        jobs,
        conservative,
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(config, vec![&fake as &dyn SubCompiler], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![
        Source::inline("A.as", mime::AS, "package {}"),
        Source::inline("B.as", mime::AS, "package {}"),
        Source::inline("C.as", mime::AS, "package {}"),
    ];
    driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    let recorded = threads.lock().unwrap();
    assert_eq!(recorded.len(), 3, "one parse1 per unit");
    recorded.clone()
}

#[test]
fn jobs1_batch1_sweep_runs_parse1_on_pool_of_one_worker() {
    let caller = std::thread::current().id();
    let recorded = compile_recording_parse1_threads(true);
    assert!(
        recorded.iter().all(|id| *id != caller),
        "parse1 must not run on the caller thread: {recorded:?}"
    );
    assert!(
        recorded.windows(2).all(|pair| pair[0] == pair[1]),
        "batch1 sweep is a single pool worker: {recorded:?}"
    );
}

/// FLEX-253 follow-up: at `jobs > 1` this fake declines
/// every batch hook (defaults), so all units take the
/// apply-loop `run_stage` fallback — which must run on one
/// pool worker, not inline on the caller thread.
#[test]
fn jobs2_declined_fallbacks_run_parse1_on_one_pool_worker() {
    let caller = std::thread::current().id();
    let recorded = compile_recording_parse1_threads_at_jobs(true, 2);
    assert!(
        recorded.iter().all(|id| *id != caller),
        "declined parse1 must not run on the caller thread: {recorded:?}"
    );
    assert!(
        recorded.windows(2).all(|pair| pair[0] == pair[1]),
        "declined fallbacks are a single pool worker: {recorded:?}"
    );
}

#[test]
fn jobs1_batch2_steps_run_parse1_off_the_caller_thread() {
    let caller = std::thread::current().id();
    let recorded = compile_recording_parse1_threads(false);
    assert!(
        recorded.iter().all(|id| *id != caller),
        "parse1 must not run on the caller thread: {recorded:?}"
    );
}
