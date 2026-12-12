//! Inheritance chains from compiled SWC libraries (see `chains`).

use flex_swc::{ancestor_chain, merge_superclass_maps, superclass_map_from_swc};
use std::collections::HashMap;

#[test]
fn synthetic_chain_orders_ancestors_first() {
    let map: HashMap<String, String> = HashMap::from([
        (
            "flash.display.Sprite".to_string(),
            "flash.display.DisplayObjectContainer".to_string(),
        ),
        (
            "flash.display.DisplayObjectContainer".to_string(),
            "flash.display.InteractiveObject".to_string(),
        ),
        (
            "flash.display.InteractiveObject".to_string(),
            "Object".to_string(),
        ),
    ]);
    let chain = ancestor_chain(&map, "flash.display.Sprite").expect("known base");
    assert_eq!(
        chain,
        vec![
            "Object".to_string(),
            "flash.display.InteractiveObject".to_string(),
            "flash.display.DisplayObjectContainer".to_string(),
            "flash.display.Sprite".to_string(),
        ],
        "most-ancestral-first, direct base included",
    );
}

#[test]
fn unknown_base_yields_no_chain() {
    let map: HashMap<String, String> = HashMap::new();
    assert!(
        ancestor_chain(&map, "Foo").is_none(),
        "unknown base stays None"
    );
    assert_eq!(
        ancestor_chain(&map, "Object"),
        Some(vec!["Object".to_string()]),
        "Object resolves to itself with no map entry",
    );
}

#[test]
fn merge_prefers_first_map() {
    let mut base: HashMap<String, String> = HashMap::from([("A".to_string(), "B".to_string())]);
    merge_superclass_maps(
        &mut base,
        HashMap::from([
            ("A".to_string(), "C".to_string()),
            ("B".to_string(), "Object".to_string()),
        ]),
    );
    assert_eq!(base.get("A").map(String::as_str), Some("B"));
    assert_eq!(base.get("B").map(String::as_str), Some("Object"));
}

#[test]
fn framework_mixin_classes_match_source_census() {
    // `[Mixin]` census of the framework project sources (12 classes):
    // mx.utils.{LegacyMobileThemeOverride, IOSPlatformVersionOverride,
    // AndroidPlatformVersionOverride}, mx.styles.StyleManagerImpl,
    // mx.messaging.config.LoaderConfig,
    // mx.managers.systemClasses.{MarshallingSupport,
    // ActiveWindowManager}, and the five mx.managers.marshalClasses
    // marshal mixins. Bare `[Mixin]` metadata has no items, so only
    // the presence reader can see it.
    let flex_home = std::env::var("FLEX_HOME").unwrap_or_default();
    let swc = std::path::PathBuf::from(&flex_home).join("frameworks/libs/framework.swc");
    if flex_home.is_empty() || !swc.is_file() {
        eprintln!("SKIP framework_mixin_classes_match_source_census: framework.swc missing");
        return;
    }
    let classes = flex_swc::mixin_classes_from_swc(&swc).expect("framework.swc must decode");
    let expected: std::collections::HashSet<&str> = [
        "mx.utils.LegacyMobileThemeOverride",
        "mx.utils.IOSPlatformVersionOverride",
        "mx.utils.AndroidPlatformVersionOverride",
        "mx.styles.StyleManagerImpl",
        "mx.messaging.config.LoaderConfig",
        "mx.managers.systemClasses.MarshallingSupport",
        "mx.managers.systemClasses.ActiveWindowManager",
        "mx.managers.marshalClasses.ToolTipManagerMarshalMixin",
        "mx.managers.marshalClasses.PopUpManagerMarshalMixin",
        "mx.managers.marshalClasses.FocusManagerMarshalMixin",
        "mx.managers.marshalClasses.DragManagerMarshalMixin",
        "mx.managers.marshalClasses.CursorManagerMarshalMixin",
    ]
    .into_iter()
    .collect();
    let actual: std::collections::HashSet<&str> = classes.iter().map(String::as_str).collect();
    assert_eq!(actual, expected);
}

#[test]
fn playerglobal_sprite_chain_matches_reference() {
    let flex_home = std::env::var("FLEX_HOME").unwrap_or_default();
    let swc =
        std::path::PathBuf::from(&flex_home).join("frameworks/libs/player/10.2/playerglobal.swc");
    if flex_home.is_empty() || !swc.is_file() {
        eprintln!("SKIP playerglobal_sprite_chain_matches_reference: playerglobal.swc missing");
        return;
    }
    let map = superclass_map_from_swc(&swc).expect("playerglobal.swc must decode");
    assert!(
        map.len() > 300,
        "playerglobal carries hundreds of classes, got {}",
        map.len()
    );
    let chain = ancestor_chain(&map, "flash.display.Sprite").expect("Sprite must resolve");
    assert_eq!(
        chain,
        vec![
            "Object",
            "flash.events.EventDispatcher",
            "flash.display.DisplayObject",
            "flash.display.InteractiveObject",
            "flash.display.DisplayObjectContainer",
            "flash.display.Sprite",
        ],
        "reference script-init dance order (most-ancestral-first)",
    );
}
