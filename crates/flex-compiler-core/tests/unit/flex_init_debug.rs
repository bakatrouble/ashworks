//! Debug-only FlexInit remote-alias leak traces (Java
//! `PreLink.codegenRemoteClassAliases`).

use flex_compiler_core::generated::{FlexInitData, emit_flex_init};

fn parses(code: &str) -> bool {
    asc_frontend::parser::parse(code).is_ok()
}

#[test]
fn flex_init_debug_remote_alias_traces() {
    // Java emits the leak trace in both the alias-registration branch
    // and its catch handler only for debug compiles.
    let data = FlexInitData {
        class_name: "_HelloWorld_FlexInit".into(),
        main_class: "HelloWorld".into(),
        remote_aliases: vec![(
            "mx.utils.ObjectProxy".into(),
            "flex.messaging.io.ObjectProxy".into(),
        )],
        debug: true,
        ..FlexInitData::default()
    };
    let debug = emit_flex_init(&data);
    assert!(parses(&debug), "{debug}");
    assert_eq!(debug.matches("remoteClassMemoryLeak").count(), 2, "{debug}");
    assert!(debug.contains("if (fbs != SystemManagerGlobals.topLevelSystemManagers[0])"));
    assert!(
        debug.contains("[\"mx.utils.ObjectProxy\",\"HelloWorld\",\"_HelloWorld_FlexInit\"]"),
        "{debug}"
    );
    assert!(
        !emit_flex_init(&FlexInitData {
            debug: false,
            ..data
        })
        .contains("remoteClassMemoryLeak")
    );
}
