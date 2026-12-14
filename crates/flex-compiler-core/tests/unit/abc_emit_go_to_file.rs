//! Flex driver go-to-definition `file=` gate
//! (`As3Compiler.java:678-679`): the file flag is `!optimize`, so
//! debug+optimize keeps `pos=`-only entries while debug+no-optimize
//! prepends `file=` with the source name (the parser origin,
//! `As3Compiler.java:274,309`).

use super::abc_emit_metadata::{compile_with_adapter, meta_table};
use flex_compiler_core::AscAdapter;

#[test]
fn asc_adapter_optimize_gates_go_to_file_item() {
    let src = "package { public class T { public var x:int; } }";
    let mut optimized = AscAdapter::new();
    optimized.debug = true;
    let table = meta_table(&compile_with_adapter(&optimized, src));
    let go = table
        .iter()
        .find(|(name, _, _)| name == "__go_to_definition_help")
        .expect("debug adapter synthesizes go-to entries");
    assert_eq!(go.1, vec!["pos".to_string()], "optimized keys: {go:?}");

    let mut unoptimized = AscAdapter::new();
    unoptimized.debug = true;
    unoptimized.optimize = false;
    let table = meta_table(&compile_with_adapter(&unoptimized, src));
    let go = table
        .iter()
        .find(|(name, _, _)| name == "__go_to_definition_help")
        .expect("debug adapter synthesizes go-to entries");
    assert_eq!(
        go.1,
        vec!["file".to_string(), "pos".to_string()],
        "unoptimized keys: {go:?}"
    );
    assert_eq!(go.2[0], "com/example/T.as", "file value is the origin");
}
