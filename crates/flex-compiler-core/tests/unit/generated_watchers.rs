//! WatcherSetupUtil extended-segment emission tests (split from
//! `generated.rs` for the 400-line cap).

use flex_compiler_core::codegen::{WatcherData, emit_watcher_setup_util};

fn parses(code: &str) -> bool {
    asc_frontend::parser::parse(code).is_ok()
}

/// Extended watcher segments (flex-mxml encodings): a suppressed
/// root consumes its id and writes nothing; a style
/// `FunctionReturnWatcher` writes with `, true`; a static leaf
/// writes `StaticPropertyWatcher` with `staticPropertyGetter`.
#[test]
fn watcher_extended_segments_emit() {
    let watcher = emit_watcher_setup_util(&WatcherData {
        class_name: "_MainWatcherSetupUtil".into(),
        main_class: "Main".into(),
        chains: Some(vec![
            (0, vec!["~suppressed~NationalDigitsType:0".to_string()]),
            (3, vec!["~getStyle~-~s~\"locale\":3".to_string()]),
            (4, vec!["$~state@change:4".to_string()]),
        ]),
    });
    assert!(parses(&watcher), "{watcher}");
    assert!(
        !watcher.contains("watchers[0]"),
        "suppressed root writes nothing:\n{watcher}"
    );
    assert!(
        watcher.contains(
            "watchers[3] = new mx.binding.FunctionReturnWatcher(\"getStyle\", target, function():Array { return [ \"locale\" ]; }, null, [bindings[3]], propertyGetter, true);"
        ),
        "style FR construction:\n{watcher}"
    );
    assert!(
        watcher.contains("watchers[3].updateParent(target);"),
        "style FR bottom:\n{watcher}"
    );
    assert!(
        watcher.contains(
            "watchers[4] = new mx.binding.StaticPropertyWatcher(\"state\", {change: true}, [bindings[4]], staticPropertyGetter);"
        ),
        "static construction:\n{watcher}"
    );
}
