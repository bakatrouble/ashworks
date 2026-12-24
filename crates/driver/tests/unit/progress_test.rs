//! Build-progress sink accounting: a driver compile
//! reports the discover → parse → semantics → codegen
//! phase sequence, a true unit total, and one
//! generated event per unit that finishes generate.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ash_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use ash_driver::{BuildPhase, BuildProgressSink, Driver, NullBenchmark, SwcAdapter};
use ash_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};

/// Lock-free-ish recording sink: phases/totals are
/// appended under a mutex from apply loops, counters
/// are atomic.
#[derive(Debug, Default)]
struct RecordingSink {
    phases: std::sync::Mutex<Vec<BuildPhase>>,
    totals: std::sync::Mutex<Vec<usize>>,
    generated: AtomicUsize,
}

impl RecordingSink {
    fn phase_sequence(&self) -> Vec<BuildPhase> {
        let phases = self.phases.lock().expect("phases lock");
        let mut sequence: Vec<BuildPhase> = Vec::new();
        for phase in phases.iter() {
            if sequence.last() != Some(phase) {
                sequence.push(*phase);
            }
        }
        sequence
    }

    fn last_total(&self) -> usize {
        self.totals
            .lock()
            .expect("totals lock")
            .last()
            .copied()
            .unwrap_or(0)
    }
}

impl BuildProgressSink for RecordingSink {
    fn phase(&self, phase: BuildPhase) {
        self.phases.lock().expect("phases lock").push(phase);
    }

    fn units_total(&self, total: usize) {
        self.totals.lock().expect("totals lock").push(total);
    }

    fn unit_generated(&self) {
        self.generated.fetch_add(1, Ordering::Relaxed);
    }
}

fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("flex-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn driver_reports_phases_and_true_unit_counts() {
    let dir = scratch_dir("progress-counts");
    let main = dir.join("Main.mxml");
    std::fs::write(
        &main,
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\n</s:Application>",
    )
    .expect("temp mxml");

    let sink = Arc::new(RecordingSink::default());
    let (asc, mxml, css, swc) = (
        AscAdapter::new(),
        MxmlAdapter::new(),
        CssAdapter::new(),
        SwcAdapter::new(),
    );
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    )
    .with_progress(sink.clone());
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let link = driver
        .compile(vec![Source::file(main, mime::MXML)], &mut symbols, &mut pre)
        .expect("progress drive must compile");

    // Phase sequence: discovery first, then the driver
    // stages in execution order (linking/writing are the
    // caller's phases, never the driver's).
    let sequence = sink.phase_sequence();
    assert_eq!(
        sequence.first(),
        Some(&BuildPhase::Discovering),
        "{sequence:?}"
    );
    let position = |phase: BuildPhase| {
        sequence
            .iter()
            .position(|p| *p == phase)
            .unwrap_or_else(|| panic!("phase {phase:?} in {sequence:?}"))
    };
    assert!(
        position(BuildPhase::Parsing) < position(BuildPhase::Semantics),
        "{sequence:?}"
    );
    assert!(
        position(BuildPhase::Semantics) < position(BuildPhase::Codegen),
        "{sequence:?}"
    );
    assert!(!sequence.contains(&BuildPhase::Linking), "{sequence:?}");
    assert!(!sequence.contains(&BuildPhase::Writing), "{sequence:?}");
    assert!(!sequence.contains(&BuildPhase::Done), "{sequence:?}");

    // True counts: the final total is the compiled unit
    // count, and every unit generated exactly once.
    let generated = sink.generated.load(Ordering::Relaxed);
    assert_eq!(
        sink.last_total(),
        link.units.len(),
        "totals: {:?}",
        sink.totals.lock().expect("lock")
    );
    assert_eq!(
        generated,
        link.units.len(),
        "generated {generated} vs units {}",
        link.units.len()
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn noop_sink_discards_events() {
    let sink = ash_driver::NoopBuildProgressSink;
    sink.phase(BuildPhase::Parsing);
    sink.units_total(3);
    sink.unit_generated();
}
