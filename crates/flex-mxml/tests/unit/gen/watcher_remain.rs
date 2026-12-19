//! Remaining watcher shapes (FLEX-147): static-class member-call
//! bases, wildcard-imported statics, cast/call inners with
//! unresolvable receivers, XML qualified selectors and predicate
//! calls, and sibling-class receivers — all against the synthetic
//! model (Java `DataBindingFirstPassEvaluator` creation order).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

#[derive(Debug)]
struct RemainModel;

fn prop(ty: &str, writable: bool, events: &[&str]) -> PropertyInfo {
    PropertyInfo {
        type_name: Some(ty.to_string()),
        writable,
        bindable: !events.is_empty(),
        bindable_events: events.iter().map(|e| ((*e).to_string(), true)).collect(),
        ..Default::default()
    }
}

fn getter_prop(ty: &str, is_static: bool) -> PropertyInfo {
    PropertyInfo {
        type_name: Some(ty.to_string()),
        writable: false,
        is_static,
        is_getter: true,
        ..Default::default()
    }
}

impl ComponentModel for RemainModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "spark.components.Group"
                | "spark.components.Application"
                | "spark.components.Label"
                | "mx.utils.StringUtil"
                | "flash.system.Capabilities"
                | "mx.core.FlexGlobals"
                | "String"
                | "Object"
                | "Helper"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "spark.components.Group" | "spark.components.Label" => {
                if q.ends_with("Label") {
                    info.properties
                        .insert("text".into(), prop("String", true, &[]));
                }
            }
            "spark.components.Application" => {
                // Document-class `name` (UIComponent) for predicate sides.
                info.properties
                    .insert("name".into(), prop("String", true, &[]));
            }
            "mx.utils.StringUtil" => {
                info.methods.insert("trim".into());
                info.method_return_types
                    .insert("trim".into(), "String".into());
            }
            "flash.system.Capabilities" => {
                info.properties
                    .insert("version".into(), getter_prop("String", true));
            }
            "mx.core.FlexGlobals" => {
                let mut app = prop("Object", true, &[]);
                app.is_static = true;
                info.properties.insert("topLevelApplication".into(), app);
            }
            "String" => {
                info.properties
                    .insert("length".into(), getter_prop("int", false));
                info.methods.insert("toUpperCase".into());
                info.method_return_types
                    .insert("toUpperCase".into(), "String".into());
            }
            "Object" => {
                info.methods.insert("toString".into());
                info.method_return_types
                    .insert("toString".into(), "String".into());
            }
            "Helper" => {
                info.properties
                    .insert("text".into(), prop("String", true, &["propertyChange"]));
                info.properties
                    .insert("myStatic".into(), getter_prop("String", true));
                info.properties
                    .insert("cfg".into(), prop("String", true, &["propertyChange"]));
                let mut cfg = info.properties.get_mut("cfg").expect("cfg").clone();
                cfg.is_static = true;
                info.properties.insert("cfg".into(), cfg);
                info.methods.insert("getStr".into());
                info.method_return_types
                    .insert("getStr".into(), "String".into());
            }
            _ => return None,
        }
        Some(info)
    }
}

fn chains(text: &str) -> Option<Vec<(usize, Vec<String>)>> {
    let doc = parse(text).unwrap();
    let mut opts = GenOptions::new("", "WatcherRemain");
    opts.component_model = Some(Arc::new(RemainModel));
    generate(&doc, &opts).unwrap().watcher_chains
}

const HEAD: &str = "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
     xmlns:s=\"library://ns.adobe.com/flex/spark\" \
     xmlns:mx=\"library://ns.adobe.com/flex/mx\">";

fn doc(body: &str, script: &str) -> String {
    format!("{HEAD}<fx:Script><![CDATA[{script}]]></fx:Script>{body}</s:Group>")
}

#[test]
fn static_class_method_call_has_no_class_watcher() {
    // `StringUtil.trim(…)` (`isStaticReference` `:1163-1179`): the
    // class identifier creates no watcher; the FR consumes id 0
    // unwritten (no events/style/children), args follow.
    let got = chains(&doc(
        "<s:Label text=\"{StringUtil.trim(untrimmed)}\"/><s:Label text=\"{dummy}\"/>",
        "import mx.utils.StringUtil; [Bindable] public var untrimmed:String; [Bindable] public var dummy:String;",
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (0, vec!["untrimmed@propertyChange:1".to_string()]),
            (1, vec!["dummy@propertyChange:2".to_string()]),
        ],
        "{got:?}"
    );
}

#[test]
fn static_class_method_trailing_segment_is_classed_fr_child() {
    // Trailing access makes the FR write with the class name set
    // (`:1401-1436`): classed FR root, arg root, trailing child.
    let got = chains(&doc(
        "<s:Label text=\"{StringUtil.trim(untrimmed).length}\"/>",
        "import mx.utils.StringUtil; [Bindable] public var untrimmed:String;",
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "~trim~-~-~target\u{1}untrimmed~mx\u{1}utils\u{1}StringUtil:0".to_string(),
                    "length@-:2".to_string()
                ]
            ),
            (0, vec!["untrimmed@propertyChange:1".to_string()]),
        ],
        "{got:?}"
    );
}

#[test]
fn static_property_member_call_roots_at_static_watcher() {
    // `Capabilities.version.toUpperCase()`: static PW root (id 0),
    // FR unwritten (id 1), dummy id 2 (`:958,1526-1567`).
    let got = chains(&doc(
        "<s:Label text=\"{Capabilities.version.toUpperCase()}\"/><s:Label text=\"{dummy}\"/>",
        "import flash.system.Capabilities; [Bindable] public var dummy:String;",
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec!["$flash\u{1}system\u{1}Capabilities~version@-:0".to_string()]
            ),
            (1, vec!["dummy@propertyChange:2".to_string()]),
        ],
        "{got:?}"
    );
    // Suppressed writable static base: only its silent id remains.
    let got = chains(&doc(
        "<s:Label text=\"{FlexGlobals.topLevelApplication.toString()}\"/><s:Label text=\"{dummy}\"/>",
        "import mx.core.FlexGlobals; [Bindable] public var dummy:String;",
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "~suppressed~mx\u{1}core\u{1}FlexGlobals\u{1}topLevelApplication:0".to_string()
                ]
            ),
            (1, vec!["dummy@propertyChange:2".to_string()]),
        ],
        "{got:?}"
    );
}

#[test]
fn wildcard_imported_static_resolves_through_model() {
    let got = chains(&doc(
        "<s:Label text=\"{Capabilities.version}\"/><s:Label text=\"{dummy}\"/>",
        "import flash.system.*; [Bindable] public var dummy:String;",
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec!["$flash\u{1}system\u{1}Capabilities~version@-:0".to_string()]
            ),
            (1, vec!["dummy@propertyChange:1".to_string()]),
        ],
        "{got:?}"
    );
}

#[test]
fn wildcard_imported_static_class_call_is_classed_fr() {
    // `import mx.utils.*;` + `StringUtil.trim(…).length`: the class
    // identifier creates no watcher (`isStaticReference`
    // `:1163-1179`); the FR roots at the class (`:1401-1436`) and
    // the trailing segment chains under it — same shapes as the
    // explicit-import case, reached through the wildcard.
    let got = chains(&doc(
        "<s:Label text=\"{StringUtil.trim(untrimmed).length}\"/><s:Label text=\"{dummy}\"/>",
        "import mx.utils.*; [Bindable] public var untrimmed:String; [Bindable] public var dummy:String;",
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "~trim~-~-~target\u{1}untrimmed~mx\u{1}utils\u{1}StringUtil:0".to_string(),
                    "length@-:2".to_string()
                ]
            ),
            (0, vec!["untrimmed@propertyChange:1".to_string()]),
            (1, vec!["dummy@propertyChange:3".to_string()]),
        ],
        "{got:?}"
    );
}

#[test]
fn cast_of_call_inner_chains_under_inner_fr() {
    // `String(makeObj()).length` / `(makeObj() as String).length`:
    // the inner FR writes as parent, trailing resolves on `String`.
    for src in ["String(makeObj()).length", "(makeObj() as String).length"] {
        let got = chains(&doc(
            &format!("<s:Label text=\"{{{src}}}\"/>"),
            "public function makeObj():Object { return null; }",
        ))
        .expect("eligible");
        assert_eq!(
            got,
            vec![(
                0,
                vec!["~makeObj~-~-~:0".to_string(), "length@-:1".to_string()]
            )],
            "{src}: {got:?}"
        );
    }
}

#[test]
fn cast_of_compound_inner_roots_trailing_at_cast_class() {
    // `String(a + b).length` (and the parenthesized-as form): the
    // binary resets leave an empty watcher list, so `length` is a
    // class-rooted PW on `String` (`:1526-1567`).
    for src in ["String(a + b).length", "((a + b) as String).length"] {
        let got = chains(&doc(
            &format!("<s:Label text=\"{{{src}}}\"/>"),
            "[Bindable] public var a:String; [Bindable] public var b:String;",
        ))
        .expect("eligible");
        assert_eq!(
            got,
            vec![
                (0, vec!["a@propertyChange:0".to_string()]),
                (0, vec!["b@propertyChange:1".to_string()]),
                (0, vec!["%String~length@-:2".to_string()]),
            ],
            "{src}: {got:?}"
        );
    }
}

#[test]
fn untyped_call_return_trailing_segment_writes_null() {
    // `getUntyped().length`: unresolvable receiver type writes
    // with null events, never suppressed (`:1030-1043,1214-1242`).
    let got = chains(&doc(
        "<s:Label text=\"{getUntyped().length}\"/><s:Label text=\"{dummy}\"/>",
        "public function getUntyped() { return \"x\"; } [Bindable] public var dummy:String;",
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec!["~getUntyped~-~-~:0".to_string(), "length@-:1".to_string()]
            ),
            (1, vec!["dummy@propertyChange:2".to_string()]),
        ],
        "{got:?}"
    );
}
