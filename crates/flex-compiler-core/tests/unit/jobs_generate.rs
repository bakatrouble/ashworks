//! Slice-5/6 parallel generate (FLEX-1): batch1 `Generate` under
//! `jobs=1` vs `jobs=4` must be identical — full projections, marks,
//! error surfaces. The parallel path is proven via a counting wrapper.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use flex_compiler_core::{
    AscAdapter, CompilationUnit, CompileConfig, CompileError as CE, CompilerSlot, CssAdapter,
    Driver, MxmlAdapter, NoPreLink, PreLink, RecordingBenchmark, Source, SubCompiler, SwcAdapter,
    SymbolTable, mime,
};

fn unit_projection(unit: &CompilationUnit) -> (String, Option<Vec<u8>>) {
    let mut referenced: Vec<&String> = unit.referenced_names.iter().collect();
    referenced.sort();
    let mut attrs: Vec<(&String, &String)> = unit.context.attributes.iter().collect();
    attrs.sort();
    let rs = &unit.resolve_state;
    (
        format!(
            "src={} wf={:?} defs={:?} deps={:?} kinds={:?} defined={:?} refs={:?} \
             impls={:?} ord={} ifdep={} ticket={:?} ph={:?} diags={:?} ctx={:?} \
             ihist={:?} nhist={:?} thist={:?} ehist={:?} amb={:?} \
             ipkg={:?} idef={:?} gen_text={:?} embeds={:?} eclasses={:?}",
            unit.source_name,
            unit.workflow,
            unit.definitions,
            unit.dependencies,
            unit.dependency_kinds,
            unit.defined_classes,
            referenced,
            unit.implements_interfaces,
            unit.implements_entry_ordinal,
            unit.interface_first_dep,
            unit.file_private_ticket,
            unit.placeholders,
            unit.diagnostics,
            attrs,
            rs.inheritance_history,
            rs.namespace_history,
            rs.type_history,
            rs.expression_history,
            rs.ambiguous,
            rs.import_packages,
            rs.import_definitions,
            unit.generated_text,
            unit.embeds,
            unit.embed_classes,
        ),
        unit.bytes.clone(),
    )
}

struct Outcome {
    result: String,
    units: Vec<(String, Option<Vec<u8>>)>,
    symbols: HashMap<String, String>,
    marks: Vec<String>,
    errors: Vec<String>,
}

fn compile_with(
    jobs: usize,
    conservative: bool,
    specs: &[(&str, String)],
    asc: &dyn SubCompiler,
    pre: &mut dyn PreLink,
) -> Outcome {
    let (mxml, css, swc) = (MxmlAdapter::new(), CssAdapter::new(), SwcAdapter::new());
    let config = CompileConfig {
        conservative,
        benchmark_details: 5,
        jobs,
        ..CompileConfig::default()
    };
    let mut bench = RecordingBenchmark::default();
    let mut symbols = SymbolTable::default();
    let (result, units, errors) = {
        let mut driver = Driver::new(config, vec![asc, &mxml, &swc, &css], &mut bench);
        let roots: Vec<Source> = specs
            .iter()
            .map(|(name, text)| Source::inline(*name, mime::AS, text.clone()))
            .collect();
        let compiled = driver.compile(roots, &mut symbols, pre);
        let errors: Vec<String> = driver.errors.iter().map(ToString::to_string).collect();
        match compiled {
            Ok(link) => (
                "Ok".to_string(),
                link.units.iter().map(unit_projection).collect(),
                errors,
            ),
            Err(e) => (format!("Err({e})"), Vec::new(), errors),
        }
    };
    Outcome {
        result,
        units,
        symbols: symbols.definitions.clone(),
        marks: bench.marks.clone(),
        errors,
    }
}

fn compile_jobs(jobs: usize, conservative: bool, specs: &[(&str, String)]) -> Outcome {
    let asc = AscAdapter::new().with_strict(false);
    let mut pre = NoPreLink;
    compile_with(jobs, conservative, specs, &asc, &mut pre)
}

fn assert_same_outcome(a: &Outcome, b: &Outcome) {
    assert_eq!(a.result, b.result, "result differs");
    assert_eq!(a.units, b.units, "unit projections differ");
    assert_eq!(a.symbols, b.symbols, "symbol tables differ");
    assert_eq!(a.marks, b.marks, "benchmark marks differ");
    assert_eq!(a.errors, b.errors, "driver errors differ");
}

fn multi_unit_specs() -> Vec<(&'static str, String)> {
    vec![
        ("pkg/Alpha.as", "package pkg { public class Alpha { public var x:int; public function run():int { return 1; } } }".to_string()),
        ("pkg/Beta.as", "package pkg { public class Beta extends Alpha { public var other:Alpha; public function go():Alpha { return other; } } }".to_string()),
        ("pkg/Gamma.as", "package pkg { import pkg.Alpha; [Event(name=\"go\", type=\"pkg.Alpha\")] public class Gamma { public var a:Alpha; } }".to_string()),
        ("pkg/Eta.as", "package pkg { public interface Eta { function act():void; } public class EtaImpl implements Eta { public function act():void {} } }".to_string()),
        ("pkg/Theta.as", "package pkg { public final class Theta extends Beta {} }".to_string()),
        ("Zeta.as", "package { public class Zeta { public var z:String; } }".to_string()),
    ]
}

#[test]
fn batch1_generate_jobs1_vs_jobs4_identical() {
    let specs = multi_unit_specs();
    let serial = compile_jobs(1, true, &specs);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    // Fixture must exercise placeholder fills: Theta references
    // Beta, so Beta is a placeholder holder (Alpha is idx 0,
    // whose fill is a no-op by design).
    assert!(
        serial
            .units
            .iter()
            .any(|(text, _)| text.contains("ph=[\"pkg.Beta\"]")),
        "placeholder fixture not exercised: {:?}",
        serial.units.iter().map(|u| &u.0).collect::<Vec<_>>()
    );
    let parallel = compile_jobs(4, true, &specs);
    assert_same_outcome(&serial, &parallel);
}

/// Impl unit (source order first) implements an interface a
/// later unit defines: serially the interface unit takes the
/// first-interface mark at its generate fill.
fn iface_specs() -> Vec<(&'static str, String)> {
    vec![
        (
            "pkg/Impl.as",
            "package pkg { public class Impl implements Eta { public function act():void {} } }"
                .to_string(),
        ),
        (
            "pkg/Eta.as",
            "package pkg { public interface Eta { function act():void; } }".to_string(),
        ),
        (
            "pkg/Other.as",
            "package pkg { public class Other { public var o:Impl; } }".to_string(),
        ),
    ]
}

#[test]
fn batch1_generate_first_interface_replay_identical() {
    let specs = iface_specs();
    let serial = compile_jobs(1, true, &specs);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert!(
        serial
            .units
            .iter()
            .any(|(text, _)| text.contains("src=pkg/Eta.as") && text.contains("ifdep=true")),
        "first-interface fixture not exercised: {:?}",
        serial.units.iter().map(|u| &u.0).collect::<Vec<_>>()
    );
    let parallel = compile_jobs(4, true, &specs);
    assert_same_outcome(&serial, &parallel);
}

/// Counting wrapper: delegates to a real AscAdapter but records
/// `generate_batch` calls, proving the driver admission +
/// parallel path actually fires at jobs=4 (and never at jobs=1).
pub(crate) struct CountingAsc {
    pub(crate) inner: AscAdapter,
    pub(crate) calls: Arc<AtomicUsize>,
}

impl SubCompiler for CountingAsc {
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
    fn parse1(&self, s: &Source, u: &mut CompilationUnit, t: &mut SymbolTable) -> Result<(), CE> {
        self.inner.parse1(s, u, t)
    }
    fn parse2(&self, s: &Source, u: &mut CompilationUnit) -> Result<(), CE> {
        self.inner.parse2(s, u)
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
    fn supports_generate_batch(&self) -> bool {
        self.inner.supports_generate_batch()
    }
    fn generate_prepare_batch(
        &self,
        items: &[(&Source, &CompilationUnit)],
        symbols: &SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<flex_compiler_core::adapters::asc_lower::PreparedGenerate, CE>>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.inner.generate_prepare_batch(items, symbols, jobs)
    }
    fn generate_emit_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        prepared: &mut [Option<flex_compiler_core::adapters::asc_lower::PreparedGenerate>],
        symbols: &SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<(), CE>>> {
        self.inner
            .generate_emit_batch(items, prepared, symbols, jobs)
    }
    fn generate_emit(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        prepared: flex_compiler_core::adapters::asc_lower::PreparedGenerate,
        symbols: &SymbolTable,
    ) -> Result<(), CE> {
        self.inner.generate_emit(source, unit, prepared, symbols)
    }
    fn generate(&self, s: &Source, u: &mut CompilationUnit, t: &mut SymbolTable) -> Result<(), CE> {
        self.inner.generate(s, u, t)
    }
    fn postprocess(&self, s: &Source, u: &mut CompilationUnit) -> Result<(), CE> {
        self.inner.postprocess(s, u)
    }
}

#[test]
fn batch1_generate_parallel_path_taken_and_identical() {
    let specs = iface_specs();
    let calls = Arc::new(AtomicUsize::new(0));
    let counting = CountingAsc {
        inner: AscAdapter::new().with_strict(false),
        calls: Arc::clone(&calls),
    };
    let mut pre = NoPreLink;
    let serial = compile_with(1, true, &specs, &counting, &mut pre);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert_eq!(calls.load(Ordering::SeqCst), 0, "jobs=1 must stay serial");
    let parallel = compile_with(4, true, &specs, &counting, &mut pre);
    assert_same_outcome(&serial, &parallel);
    assert!(
        calls.load(Ordering::SeqCst) >= 1,
        "jobs=4 must take the admitted generate_batch path"
    );
}

/// `[Style]` without `name` fails only inside the generate
/// extension sweep: two broken units, first in source order wins.
#[test]
fn batch1_generate_error_first_in_source_order() {
    let specs: Vec<(&str, String)> = vec![
        (
            "pkg/Good1.as",
            "package pkg { public class Good1 { public var v:int; } }".to_string(),
        ),
        (
            "pkg/Bad.as",
            "package pkg { [Style(type=\"String\")] public class Bad { public var v:int; } }"
                .to_string(),
        ),
        (
            "pkg/Good2.as",
            "package pkg { public class Good2 { public var w:String; } }".to_string(),
        ),
        (
            "pkg/Bad2.as",
            "package pkg { [Style(type=\"int\")] public class Bad2 { public var v:int; } }"
                .to_string(),
        ),
    ];
    let serial = compile_jobs(1, true, &specs);
    assert!(serial.result.starts_with("Err("), "{}", serial.result);
    assert!(
        serial.result.contains("Generate") && serial.result.contains("Bad.as"),
        "first generate error must surface: {}",
        serial.result
    );
    assert!(!serial.result.contains("Bad2.as"), "{}", serial.result);
    let parallel = compile_jobs(4, true, &specs);
    assert_same_outcome(&serial, &parallel);
}

/// Embed-bearing units (slice 6: record deltas replayed in
/// source order): jobs=1 vs 4 identical on the parallel path.
#[test]
fn batch1_generate_embed_bearing_identical() {
    let specs: Vec<(&str, String)> = vec![
        ("pkg/Alpha.as", "package pkg { public class Alpha { public var x:int; } }".to_string()),
        (
            "pkg/Pic.as",
            "package pkg { public class Pic { [Embed(source=\"dot.png\")] public var img:Class; } }".to_string(),
        ),
        ("pkg/User.as", "package pkg { public class User { public var p:Pic; } }".to_string()),
    ];
    let serial = compile_jobs(1, true, &specs);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert!(
        serial
            .units
            .iter()
            .any(|(text, _)| text.contains("embeds=[UnitEmbed")),
        "embed fixture not exercised: {:?}",
        serial.units.iter().map(|u| &u.0).collect::<Vec<_>>()
    );
    let parallel = compile_jobs(4, true, &specs);
    assert_same_outcome(&serial, &parallel);
}

/// A ticket-assigning pre-link (slice 6): assignment runs in
/// the serial replay at the exact serial point, tickets intact.
struct TicketPreLink;

impl PreLink for TicketPreLink {
    fn run(&mut self, _sources: &mut Vec<Source>, _units: &mut Vec<CompilationUnit>) -> bool {
        false
    }
    fn post_run(&mut self, _units: &mut Vec<CompilationUnit>) {}
    fn assign_file_private_tickets(
        &mut self,
        units: &mut [CompilationUnit],
        idx: usize,
        _factor: u32,
    ) {
        units[idx].file_private_ticket = Some(u32::try_from(idx).unwrap_or(0) + 7);
    }
}

#[test]
fn batch1_generate_ticket_prelink_replay_identical() {
    let specs = multi_unit_specs();
    let asc = AscAdapter::new().with_strict(false);
    let mut pre = TicketPreLink;
    let serial = compile_with(1, true, &specs, &asc, &mut pre);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert!(
        serial
            .units
            .iter()
            .any(|(text, _)| text.contains("ticket=Some(7)")),
        "ticket fixture not exercised: {:?}",
        serial.units.iter().map(|u| &u.0).collect::<Vec<_>>()
    );
    let parallel = compile_with(4, true, &specs, &asc, &mut pre);
    assert_same_outcome(&serial, &parallel);
}

#[test]
fn jobs_zero_and_batch2_fall_back_serial() {
    let specs = multi_unit_specs();
    let serial = compile_jobs(1, true, &specs);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert_same_outcome(&serial, &compile_jobs(0, true, &specs));
    let batch2_serial = compile_jobs(1, false, &specs);
    assert_eq!(
        batch2_serial.result,
        "Ok",
        "{}",
        batch2_serial.errors.join("; ")
    );
    assert_same_outcome(&batch2_serial, &compile_jobs(4, false, &specs));
}
