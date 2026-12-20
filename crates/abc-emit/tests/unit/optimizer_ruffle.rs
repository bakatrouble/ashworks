//! Behavioral differential tests for the stage 3 optimizer passes
//! using the installed Ruffle binary (`/usr/bin/ruffle`) as an
//! external, test-only oracle: the same AS3 program is emitted once
//! unoptimized and once through [`optimize_abc`], both are wrapped
//! in a minimal SWF, executed under Ruffle, and the observable
//! `trace()` output is compared (never bytecode/SWF bytes).
//!
//! Gated: this test only runs when `FLEXSDK_RUFFLE_ORACLE=1` is
//! set. Binary selection, headless-vs-windowed detection, the
//! bounded invocation, and trace parsing live in
//! `super::ruffle_harness`: a `--headless`-capable (vendored)
//! binary runs display-free, otherwise the desktop binary runs
//! windowed under a display (see
//! for the Xvfb recipe). Without the gate (or without the binary)
//! it returns immediately.

use ash_abc_core::optimizer::file::{optimize_abc, optimize_abc_with, optimize_abc_with_roots};
use ash_abc_emit::Emitter;

use super::ruffle_harness::{ruffle_bin, run_ruffle_bounded};

fn emit_no_omit(src: &str) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_omit_trace(false);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

/// Minimal SWF: FileAttributes(AS3) + SetBackgroundColor +
/// ScriptLimits + lazy DoABC2 + SymbolClass(root class) + ShowFrame.
/// The document class must extend `flash.display.Sprite`.
fn wrap_swf(abc: &[u8], class: &str) -> Vec<u8> {
    fn bits(out: &mut Vec<u8>, value: u32, n: u32) {
        for i in (0..n).rev() {
            out.push(u8::try_from((value >> i) & 1).unwrap_or(0));
        }
    }
    fn rect() -> Vec<u8> {
        let mut bitvec: Vec<u8> = Vec::new();
        bits(&mut bitvec, 15, 5);
        for v in [0u32, 11000, 0, 8000] {
            bits(&mut bitvec, v, 15);
        }
        while !bitvec.len().is_multiple_of(8) {
            bitvec.push(0);
        }
        bitvec
            .chunks(8)
            .map(|c| c.iter().fold(0u8, |a, b| (a << 1) | b))
            .collect()
    }
    fn tag(out: &mut Vec<u8>, code: u16, payload: &[u8]) {
        if payload.len() < 63 {
            let len16 = u16::try_from(payload.len()).unwrap_or(0x3f);
            out.extend_from_slice(&((code << 6) | len16).to_le_bytes());
        } else {
            out.extend_from_slice(&(((code << 6) | 0x3f).to_le_bytes()));
            let len32 = u32::try_from(payload.len()).unwrap_or(u32::MAX);
            out.extend_from_slice(&len32.to_le_bytes());
        }
        out.extend_from_slice(payload);
    }
    let mut doabc: Vec<u8> = Vec::new();
    doabc.extend_from_slice(&1u32.to_le_bytes()); // LAZY_INITIALIZE
    doabc.push(0); // empty name
    doabc.extend_from_slice(abc);
    let mut sym: Vec<u8> = Vec::new();
    sym.extend_from_slice(&1u16.to_le_bytes());
    sym.extend_from_slice(&0u16.to_le_bytes());
    sym.extend_from_slice(class.as_bytes());
    sym.push(0);
    let mut body = rect();
    body.extend_from_slice(&(24u16 << 8).to_le_bytes());
    body.extend_from_slice(&1u16.to_le_bytes());
    tag(&mut body, 69, &[0x08, 0, 0, 0]); // FileAttributes AS3
    tag(&mut body, 9, &[0xff, 0xff, 0xff]); // SetBackgroundColor
    tag(&mut body, 93, &[0, 0]); // ScriptLimits
    tag(&mut body, 82, &doabc); // DoABC2
    tag(&mut body, 76, &sym); // SymbolClass
    tag(&mut body, 1, &[]); // ShowFrame
    tag(&mut body, 0, &[]); // End
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"FWS");
    out.push(10);
    let total = u32::try_from(body.len() + 8).unwrap_or(u32::MAX);
    out.extend_from_slice(&total.to_le_bytes());
    out.extend_from_slice(&body);
    out
}

/// Run one SWF under Ruffle (bounded by `timeout`, headless when
/// the binary supports it) and return the observable trace
/// messages in order; see `super::ruffle_harness` for the exit-code
/// mapping (headless cap exit 3 is accepted like the windowed
/// `timeout` kill — the exact-vector assertions decide).
fn run_ruffle(swf: &[u8], tag_name: &str) -> Vec<String> {
    let path = std::env::temp_dir().join(format!(
        "optpasses-ruffle-{}-{tag_name}.swf",
        std::process::id()
    ));
    std::fs::write(&path, swf).expect("write swf");
    run_ruffle_bounded(&ruffle_bin(), &path)
}

const DOC_SRC: &str = "package {\n\
import flash.display.Sprite;\n\
public class Doc extends Sprite {\n\
public function Doc() {\n\
trace(\"start\");\n\
var s:int = 0;\n\
for (var i:int = 0; i < 3; i++) { s += i; }\n\
trace(s);\n\
helper();\n\
trace(\"end\");\n\
}\n\
private function helper():void { trace(\"h\"); return; trace(\"dead\"); }\n\
}\n\
}\n";

const TRYCATCH_SRC: &str = "package {\n\
import flash.display.Sprite;\n\
public class Doc2 extends Sprite {\n\
public function Doc2() {\n\
var s:int = 0;\n\
try { for (var i:int = 0; i < 4; i++) { s += i; } } catch (e:Error) { s = -1; }\n\
switch (s) { case 6: trace(\"six\"); break; default: trace(\"other\"); }\n\
trace(s < 10);\n\
trace(NaN < 1);\n\
trace(\"done\");\n\
}\n\
}\n\
}\n";

#[test]
fn ruffle_differential_optimizer_off_vs_on() {
    if std::env::var("FLEXSDK_RUFFLE_ORACLE").as_deref() != Ok("1") {
        eprintln!("skipping Ruffle differential (set FLEXSDK_RUFFLE_ORACLE=1)");
        return;
    }
    let bin = ruffle_bin();
    if !bin.is_file() {
        eprintln!(
            "skipping Ruffle differential (no binary at {})",
            bin.display()
        );
        return;
    }
    // Loop + dead code after return in helper(): dead-code pass fires.
    let off = emit_no_omit(DOC_SRC);
    let (on, stats) = optimize_abc(&off).expect("optimize doc");
    assert!(
        stats.dead_removed > 0,
        "expected dead code removed: {stats:?}"
    );
    let expected = vec!["start".to_string(), "3".into(), "h".into(), "end".into()];
    let off_traces = run_ruffle(&wrap_swf(&off, "Doc"), "doc-off");
    let on_traces = run_ruffle(&wrap_swf(&on, "Doc"), "doc-on");
    assert_eq!(off_traces, expected, "unoptimized doc traces");
    assert_eq!(on_traces, off_traces, "optimized doc traces must match");
    // try/catch + switch + NaN comparison: jump threading fires and
    // the NaN comparison result (false) is preserved verbatim.
    let off = emit_no_omit(TRYCATCH_SRC);
    let (on, stats) = optimize_abc(&off).expect("optimize trycatch");
    assert!(
        stats.jumps_threaded > 0,
        "expected jump threading: {stats:?}"
    );
    let expected = vec![
        "six".to_string(),
        "true".into(),
        "false".into(),
        "done".into(),
    ];
    let off_traces = run_ruffle(&wrap_swf(&off, "Doc2"), "try-off");
    let on_traces = run_ruffle(&wrap_swf(&on, "Doc2"), "try-on");
    assert_eq!(off_traces, expected, "unoptimized trycatch traces");
    assert_eq!(
        on_traces, off_traces,
        "optimized trycatch traces must match"
    );
}

const TREESHAKE_SRC: &str = "package {\n\
import flash.display.Sprite;\n\
public class Doc3 extends Sprite {\n\
public function Doc3() {\n\
trace(\"start\");\n\
var u:Used3 = new Used3();\n\
u.hello();\n\
trace(\"end\");\n\
}\n\
}\n\
public class Used3 extends Sprite {\n\
public function Used3() {}\n\
public function hello():void { trace(\"used\"); }\n\
}\n\
public class Unused3 extends Sprite {\n\
public function Unused3() { trace(\"UNUSED-RAN\"); }\n\
}\n\
}\n";

/// Stage 5: under explicit closed-world roots (`Doc3` is the SWF
/// document class), the provably unreachable `Unused3` is removed
/// and observable traces are unchanged. `Used3` stays (referenced
/// by the constructor body); `Unused3`'s constructor never ran in
/// either variant (class definition alone does not construct).
#[test]
fn ruffle_differential_tree_shaking() {
    if std::env::var("FLEXSDK_RUFFLE_ORACLE").as_deref() != Ok("1") {
        eprintln!("skipping Ruffle differential (set FLEXSDK_RUFFLE_ORACLE=1)");
        return;
    }
    let bin = ruffle_bin();
    if !bin.is_file() {
        eprintln!(
            "skipping Ruffle differential (no binary at {})",
            bin.display()
        );
        return;
    }
    let off = emit_no_omit(TREESHAKE_SRC);
    let roots = vec!["Doc3".to_string()];
    let sel = ash_abc_core::PassSelection::only(ash_abc_core::OptimizePass::TreeShaking);
    let (on, stats) = optimize_abc_with_roots(&off, sel, Some(&roots)).expect("tree shake");
    assert!(
        stats.classes_removed >= 1,
        "expected Unused3 removal: {stats:?}"
    );
    let verified = ash_abc_core::verify_abc(&on).expect("decodes");
    assert!(verified.is_ok(), "failures: {:?}", verified.failures);
    let expected = vec!["start".to_string(), "used".into(), "end".into()];
    let off_traces = run_ruffle(&wrap_swf(&off, "Doc3"), "shake-off");
    let on_traces = run_ruffle(&wrap_swf(&on, "Doc3"), "shake-on");
    assert_eq!(off_traces, expected, "unshaken traces");
    assert_eq!(on_traces, off_traces, "tree-shaken traces must match");
}

/// Pool cleanup: dead-code removal orphans the dead `trace("dead")`
/// string in `DOC_SRC`'s helper; pool cleanup (running after the
/// per-body passes) removes it. Observable traces must match the
/// unoptimized program exactly.
#[test]
fn ruffle_differential_pool_cleanup() {
    if std::env::var("FLEXSDK_RUFFLE_ORACLE").as_deref() != Ok("1") {
        eprintln!("skipping Ruffle differential (set FLEXSDK_RUFFLE_ORACLE=1)");
        return;
    }
    let bin = ruffle_bin();
    if !bin.is_file() {
        eprintln!(
            "skipping Ruffle differential (no binary at {})",
            bin.display()
        );
        return;
    }
    let off = emit_no_omit(DOC_SRC);
    let sel = ash_abc_core::PassSelection::only(ash_abc_core::OptimizePass::DeadCode)
        .with(ash_abc_core::OptimizePass::PoolCleanup);
    let (on, stats) = optimize_abc_with(&off, sel).expect("optimize doc");
    assert!(
        stats.dead_removed > 0,
        "expected dead code removed: {stats:?}"
    );
    assert!(
        stats.pool_entries_removed > 0,
        "expected pool cleanup to fire: {stats:?}"
    );
    let verified = ash_abc_core::verify_abc(&on).expect("decodes");
    assert!(verified.is_ok(), "failures: {:?}", verified.failures);
    let expected = vec!["start".to_string(), "3".into(), "h".into(), "end".into()];
    let off_traces = run_ruffle(&wrap_swf(&off, "Doc"), "pool-off");
    let on_traces = run_ruffle(&wrap_swf(&on, "Doc"), "pool-on");
    assert_eq!(off_traces, expected, "unoptimized doc traces");
    assert_eq!(on_traces, off_traces, "pool-cleaned doc traces must match");
}

const PUREPOP_SRC: &str = "package {\n\
import flash.display.Sprite;\n\
public class Doc4 extends Sprite {\n\
public function Doc4() {\n\
trace(\"start\");\n\
42;\n\
\"deadstring\";\n\
7;\n\
var s:int = 0;\n\
for (var i:int = 0; i < 3; i++) { s += i; }\n\
trace(s);\n\
trace(\"end\");\n\
}\n\
}\n\
}\n";

/// Pure-pop: the emitter lowers the literal expression statements
/// (`42;`, `"deadstring";`, `7;`) to reachable `push*; pop` pairs;
/// explicit-only pure-pop removal must fire and observable traces
/// must be identical. Same gate/oracle as the other differentials.
#[test]
fn ruffle_differential_pure_pop() {
    if std::env::var("FLEXSDK_RUFFLE_ORACLE").as_deref() != Ok("1") {
        eprintln!("skipping Ruffle differential (set FLEXSDK_RUFFLE_ORACLE=1)");
        return;
    }
    let bin = ruffle_bin();
    if !bin.is_file() {
        eprintln!(
            "skipping Ruffle differential (no binary at {})",
            bin.display()
        );
        return;
    }
    let off = emit_no_omit(PUREPOP_SRC);
    let sel = ash_abc_core::PassSelection::only(ash_abc_core::OptimizePass::PurePop);
    let (on, stats) = optimize_abc_with(&off, sel).expect("pure-pop optimize");
    assert!(
        stats.pure_pops_removed > 0,
        "expected pure-pop pairs removed: {stats:?}"
    );
    assert_eq!(stats.dead_removed, 0, "pure-pop only: {stats:?}");
    let verified = ash_abc_core::verify_abc(&on).expect("decodes");
    assert!(verified.is_ok(), "failures: {:?}", verified.failures);
    let expected = vec!["start".to_string(), "3".into(), "end".into()];
    let off_traces = run_ruffle(&wrap_swf(&off, "Doc4"), "purepop-off");
    let on_traces = run_ruffle(&wrap_swf(&on, "Doc4"), "purepop-on");
    assert_eq!(off_traces, expected, "unoptimized traces");
    assert_eq!(on_traces, off_traces, "pure-pop traces must match");
}

const CONST_SRC: &str = "package {\n\
import flash.display.Sprite;\n\
public class Doc5 extends Sprite {\n\
public function Doc5() {\n\
trace(\"start\");\n\
trace(1 + 2);\n\
var a:int = 2147483647;\n\
trace(a + 1);\n\
trace(6 * 7);\n\
trace(84 / 4);\n\
trace(17 % 5);\n\
if (1 < 2) { trace(\"less-yes\"); } else { trace(\"less-no\"); }\n\
if (2 < 1) { trace(\"lt-yes\"); } else { trace(\"lt-no\"); }\n\
if (true) { trace(\"true-yes\"); }\n\
if (NaN) { trace(\"nan-yes\"); } else { trace(\"nan-no\"); }\n\
trace(0 - 5);\n\
trace(2147483647 + 1);\n\
trace(3 < 4);\n\
trace(1.5 + 2.5);\n\
var s:int = 0;\n\
for (var i:int = 0; i < 3; i++) { s += i; }\n\
trace(s);\n\
trace(\"end\");\n\
}\n\
}\n\
}\n";

/// Const-fold + const-branch: literal int arithmetic, exact
/// division/modulo, literal comparisons and constant conditions
/// fold/simplify; the overflow literal (`2147483647 + 1`, a
/// must-not-fold) and the `getlocal` shape (`a + 1`) execute
/// identically either way. Same gate/oracle as the above.
#[test]
fn ruffle_differential_const_passes() {
    if std::env::var("FLEXSDK_RUFFLE_ORACLE").as_deref() != Ok("1") {
        eprintln!("skipping Ruffle differential (set FLEXSDK_RUFFLE_ORACLE=1)");
        return;
    }
    let bin = ruffle_bin();
    if !bin.is_file() {
        eprintln!(
            "skipping Ruffle differential (no binary at {})",
            bin.display()
        );
        return;
    }
    let off = emit_no_omit(CONST_SRC);
    let sel = ash_abc_core::PassSelection::only(ash_abc_core::OptimizePass::ConstFold)
        .with(ash_abc_core::OptimizePass::ConstBranch);
    let (on, stats) = optimize_abc_with(&off, sel).expect("const optimize");
    assert!(stats.const_folds > 0, "expected literal folds: {stats:?}");
    assert!(
        stats.const_branches > 0,
        "expected literal branches simplified: {stats:?}"
    );
    let verified = ash_abc_core::verify_abc(&on).expect("decodes");
    assert!(verified.is_ok(), "failures: {:?}", verified.failures);
    // Note: `a + 1` traces the double 2147483648 (no convert_i on
    // the trace argument), same as the literal overflow shape.
    let expected: Vec<String> =
        "start 3 2147483648 42 21 2 less-yes lt-no true-yes nan-no -5 2147483648 true 4 3 end"
            .split(' ')
            .map(ToString::to_string)
            .collect();
    let off_traces = run_ruffle(&wrap_swf(&off, "Doc5"), "const-off");
    let on_traces = run_ruffle(&wrap_swf(&on, "Doc5"), "const-on");
    assert_eq!(off_traces, expected, "unoptimized traces");
    assert_eq!(on_traces, off_traces, "const-optimized traces must match");
}
