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
            "watchers[3] = new mx.binding.FunctionReturnWatcher(\"getStyle\", target, function():Array"
        ) && watcher.contains("return [\"locale\"];")
            && watcher.contains("}, null, [bindings[3]], propertyGetter, true);"),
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

/// Repeater item watchers construct from their parent
/// (`WatcherSetupUtil.vm:150-152`); a null-events (`@-`) segment
/// writes the template's `null` object; a document-class static
/// keeps `staticPropertyGetter` with the `import`/`updateParent`
/// bottom (`WatcherSetupUtil.vm:93-95,133-141`).
#[test]
fn watcher_repitem_null_events_and_doc_static_emit() {
    let watcher = emit_watcher_setup_util(&WatcherData {
        class_name: "_MainWatcherSetupUtil".into(),
        main_class: "Main".into(),
        chains: Some(vec![
            (
                0,
                vec![
                    "rep@propertyChange:0".to_string(),
                    "dataProvider@-:1".to_string(),
                    "~repItem~:2".to_string(),
                    "name@-:3".to_string(),
                ],
            ),
            (
                1,
                vec!["$flash\u{1}system\u{1}Capabilities~version@-:4".to_string()],
            ),
            (2, vec!["$Main~myStatic@-:5".to_string()]),
        ]),
    });
    assert!(parses(&watcher), "{watcher}");
    assert!(
        watcher.contains("watchers[2] = new mx.binding.RepeaterItemWatcher(watchers[1]);"),
        "repitem construction:\n{watcher}"
    );
    assert!(
        watcher.contains(
            "watchers[3] = new mx.binding.PropertyWatcher(\"name\", null, [bindings[0]], null);"
        ),
        "null-events construction:\n{watcher}"
    );
    assert!(
        watcher.contains("watchers[1].addChild(watchers[2]);"),
        "repitem bottom:\n{watcher}"
    );
    assert!(
        watcher.contains(
            "watchers[4] = new mx.binding.StaticPropertyWatcher(\"version\", null, [bindings[1]], null);"
        ),
        "getter-only static null construction:\n{watcher}"
    );
    assert!(
        watcher.contains("watchers[4].updateParent(flash.system.Capabilities);"),
        "foreign static bottom:\n{watcher}"
    );
    assert!(
        watcher.contains(
            "watchers[5] = new mx.binding.StaticPropertyWatcher(\"myStatic\", null, [bindings[2]], staticPropertyGetter);"
        ),
        "document static construction:\n{watcher}"
    );
    assert!(
        watcher.contains("import Main;") && watcher.contains("watchers[5].updateParent(Main);"),
        "document static bottom:\n{watcher}"
    );
}

/// Repeater-component roots (`~repComp~…`, destination repeater
/// level > 1 via `watchRootProperty`,
/// `DataBindingFirstPassEvaluator.java:1549-1555`) construct as
/// `RepeaterComponentWatcher` with the template's unconditional
/// `propertyGetter` (`WatcherSetupUtil.vm:145-148`) and a plain
/// `updateParent(target)` bottom; their `dataProvider` /
/// `RepeaterItemWatcher` children keep the repeater-item shapes.
#[test]
fn watcher_repcomp_root_emits() {
    let watcher = emit_watcher_setup_util(&WatcherData {
        class_name: "_MainWatcherSetupUtil".into(),
        main_class: "Main".into(),
        chains: Some(vec![(
            2,
            vec![
                "~repComp~inner@propertyChange:5".to_string(),
                "dataProvider@-:6".to_string(),
                "~repItem~:7".to_string(),
            ],
        )]),
    });
    assert!(parses(&watcher), "{watcher}");
    assert!(
        watcher.contains(
            "watchers[5] = new mx.binding.RepeaterComponentWatcher(\"inner\", {propertyChange: true}, [bindings[2]], propertyGetter);"
        ),
        "repcomp construction:\n{watcher}"
    );
    assert!(
        watcher.contains("watchers[5].updateParent(target);"),
        "repcomp bottom:\n{watcher}"
    );
    assert!(
        watcher.contains("watchers[5].addChild(watchers[6]);")
            && watcher.contains("watchers[7] = new mx.binding.RepeaterItemWatcher(watchers[6]);"),
        "repcomp children:\n{watcher}"
    );
}

/// A static leaf created at destination level > 1 is also a
/// `RepeaterComponentWatcher` (`watchRootProperty` creates the
/// watcher before `findEvents` marks it static,
/// `DataBindingFirstPassEvaluator.java:1549-1555,166-173`; the
/// template dispatch checks the RCW class first,
/// `WatcherSetupUtil.vm:159-164`): construction keeps the
/// unconditional `propertyGetter`, and the class bottom still
/// reparents to the static's class (`:93-99`).
#[test]
fn watcher_repcomp_static_root_emits() {
    let watcher = emit_watcher_setup_util(&WatcherData {
        class_name: "_MainWatcherSetupUtil".into(),
        main_class: "Main".into(),
        chains: Some(vec![(
            2,
            vec!["~repComp~version@-~flash\u{1}system\u{1}Capabilities:5".to_string()],
        )]),
    });
    assert!(parses(&watcher), "{watcher}");
    assert!(
        watcher.contains(
            "watchers[5] = new mx.binding.RepeaterComponentWatcher(\"version\", null, [bindings[2]], propertyGetter);"
        ),
        "static repcomp construction:\n{watcher}"
    );
    assert!(
        watcher.contains("watchers[5].updateParent(flash.system.Capabilities);"),
        "static repcomp class bottom:\n{watcher}"
    );
}

/// Classed FR roots (`StringUtil.trim(…)` trailing) and
/// class-rooted property watchers (`String(a + b).length`): both
/// carry a class name, so constructions pass `null` for the
/// getter and bottoms write `import <Class>` +
/// `updateParent(<Class>)` (`WatcherSetupUtil.vm:93-99,108-142`).
#[test]
fn watcher_classed_fr_and_classpw_emit() {
    let watcher = emit_watcher_setup_util(&WatcherData {
        class_name: "_MainWatcherSetupUtil".into(),
        main_class: "Main".into(),
        chains: Some(vec![
            (
                0,
                vec![
                    "~trim~-~-~target\u{1}untrimmed~mx\u{1}utils\u{1}StringUtil:0".to_string(),
                    "length@-:2".to_string(),
                ],
            ),
            (0, vec!["untrimmed@propertyChange:1".to_string()]),
            (1, vec!["%String~length@-:3".to_string()]),
        ]),
    });
    assert!(parses(&watcher), "{watcher}");
    assert!(
        watcher.contains(
            "watchers[0] = new mx.binding.FunctionReturnWatcher(\"trim\", target, function():Array"
        ) && watcher.contains("return [target.untrimmed];")
            && watcher.contains("}, null, [bindings[0]], null);"),
        "classed FR passes null getter:\n{watcher}"
    );
    assert!(
        watcher.contains("import mx.utils.StringUtil;")
            && watcher.contains("watchers[0].updateParent(mx.utils.StringUtil);"),
        "classed FR class bottom:\n{watcher}"
    );
    assert!(
        watcher.contains(
            "watchers[3] = new mx.binding.PropertyWatcher(\"length\", null, [bindings[1]], null);"
        ),
        "classpw construction:\n{watcher}"
    );
    assert!(
        watcher.contains("import String;") && watcher.contains("watchers[3].updateParent(String);"),
        "classpw class bottom:\n{watcher}"
    );
}

/// Mid-path index expressions read through the setup target:
/// only the document-rooted head identifier is prefixed
/// (`target.aStr.length`, not `target.aStr.target.length`), and
/// string contents stay bare (`WatcherSetupUtil.vm`
/// evaluation-part rendering).
#[test]
fn watcher_ae_dotted_index_expr_roots_once() {
    let watcher = emit_watcher_setup_util(&WatcherData {
        class_name: "_MainWatcherSetupUtil".into(),
        main_class: "Main".into(),
        chains: Some(vec![
            (
                0,
                vec![
                    "items@propertyChange:0".to_string(),
                    "[aStr\u{1}length]:1".to_string(),
                    "~suppressed~length:4".to_string(),
                ],
            ),
            (
                0,
                vec![
                    "aStr@propertyChange:2".to_string(),
                    "length@-:3".to_string(),
                ],
            ),
        ]),
    });
    assert!(parses(&watcher), "{watcher}");
    assert!(
        watcher.contains("function():*") && watcher.contains("return target.aStr.length;"),
        "dotted AE expr roots once:\n{watcher}"
    );
    assert!(
        !watcher.contains("target.aStr.target.length"),
        "no double rooting:\n{watcher}"
    );
}
