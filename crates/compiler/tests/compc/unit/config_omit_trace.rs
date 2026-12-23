//! `compc` omit-trace-statements spellings: the canonical
//! `-compiler.omit-trace-statements` and its `-omit-trace-statements`
//! alias both parse (the reference `compc -help compiler` lists the
//! pair; bare is true, `=false` reads false).

use ash_compiler::compc::args::CompcInvocation;

fn argv(raw: &[&str]) -> Vec<String> {
    raw.iter().map(ToString::to_string).collect()
}

fn parse_ok(raw: &[&str]) -> CompcInvocation {
    CompcInvocation::parse(&argv(raw))
        .unwrap_or_else(|e| panic!("expected accept for {raw:?}, got: {}", e.line))
}

#[test]
fn omit_trace_spellings_both_aliases() {
    assert_eq!(
        parse_ok(&["-compiler.omit-trace-statements=false"]).omit_trace_statements,
        Some(false)
    );
    assert_eq!(
        parse_ok(&["-omit-trace-statements=false"]).omit_trace_statements,
        Some(false)
    );
    assert_eq!(
        parse_ok(&["-compiler.omit-trace-statements"]).omit_trace_statements,
        Some(true)
    );
    assert_eq!(
        parse_ok(&["-omit-trace-statements"]).omit_trace_statements,
        Some(true)
    );
}
