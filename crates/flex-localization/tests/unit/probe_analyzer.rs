//! Java probe adaptation for `compres-analyzer-probe` message texts:
//! the five data-service analyzer `CompilerMessage` classes resolve
//! through `flex2/compiler_en.properties:162-167`. (The analyzer
//! *logic* that raises them has no Rust equivalent —
//! `flex-mxml/src/lib.rs` states "No builders, no analyzers yet";
//! recorded in `docs/workflow/probe-adaptation.md`.)

use flex_localization::lookup_en;

#[test]
fn data_service_analyzer_messages_match_reference_catalog() {
    // `WebServiceAnalyzer.OperationRequiresName` /
    // `RequestRequiresFormat`, `RemoteObjectAnalyzer.MethodRequiresName`
    // / `ArgumentsNoAttributes`, `HTTPServiceAnalyzer.RequestNoAttributes`.
    let cases = [
        (
            "compiler.mxml.analyzer.WebServiceAnalyzer.OperationRequiresName",
            "Operation requires a name attribute.",
        ),
        (
            "compiler.mxml.analyzer.WebServiceAnalyzer.RequestRequiresFormat",
            "Request may only have 'format' attribute.",
        ),
        (
            "compiler.mxml.analyzer.RemoteObjectAnalyzer.MethodRequiresName",
            "Method requires a name attribute.",
        ),
        (
            "compiler.mxml.analyzer.RemoteObjectAnalyzer.ArgumentsNoAttributes",
            "Arguments may not have attributes.",
        ),
        (
            "compiler.mxml.analyzer.HTTPServiceAnalyzer.RequestNoAttributes",
            "Request may not have attributes.",
        ),
    ];
    for (key, expected) in cases {
        assert_eq!(lookup_en(key), Some(expected), "{key}");
    }
}
