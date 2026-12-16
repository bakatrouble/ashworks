//! `compiler.omit-trace-statements` emission gate: `EmitOptions`
//! carries the resolved toggle and the emitter combines it with
//! `debug` (`omitTrace = !debug && omitTraceStatements`,
//! `SymbolTable.java:230`).

use flex_compiler_core::AscAdapter;

use super::abc_emit_metadata::{compile_with_adapter, pool_strings};

#[test]
fn omit_trace_statements_gate_trace_emission() {
    let src = "package { public class C { public function C() { trace(\"zqxhello\"); } } }";
    let program = asc_frontend::parser::parse(src).expect("fixture must parse");
    let emit = |debug: bool, omit_trace_statements: bool| {
        let bytes = flex_compiler_core::abc_emit::emit_program_abc_with_opts(
            &program,
            None,
            &flex_compiler_core::abc_emit::EmitOptions {
                debug,
                omit_trace_statements,
                ..Default::default()
            },
        )
        .expect("emit");
        pool_strings(&bytes).iter().any(|s| s == "zqxhello")
    };
    assert!(!emit(false, true), "omit on strips the trace literal");
    assert!(emit(false, false), "omit off keeps the trace literal");
    assert!(emit(true, true), "debug overrides omit");

    // The adapter plumbing carries the same gate into whole-unit compiles.
    let mut asc = AscAdapter::new();
    asc.omit_trace_statements = false;
    let kept = compile_with_adapter(&asc, src);
    assert!(
        pool_strings(&kept).iter().any(|s| s == "zqxhello"),
        "adapter omit=false keeps the trace literal"
    );
    let stripped = compile_with_adapter(&AscAdapter::new(), src);
    assert!(
        !pool_strings(&stripped).iter().any(|s| s == "zqxhello"),
        "adapter default (omit on) strips the trace literal"
    );
}
