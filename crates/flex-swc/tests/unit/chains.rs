//! Inheritance chains from compiled SWC libraries (see `chains`).

use flex_swc::{
    ancestor_chain, class_effect_triggers_from_swc, class_inheriting_styles_from_swc,
    dynamic_classes_from_swc, effect_trigger_from_items, inheriting_style_from_items,
    merge_superclass_maps, superclass_map_from_swc,
};
use std::collections::HashMap;
use std::path::PathBuf;

/// Located reference SWC (shared locator, FLEX-268) or a canonical
/// visible skip.
fn sdk_swc(rel: &str, context: &str) -> Option<PathBuf> {
    let home = golden_harness::reference_sdk::reference_sdk_home_or_skip(context)?;
    let swc = home.join(rel);
    if !swc.is_file() {
        eprintln!("SKIP {context}: SWC missing under located SDK home");
        return None;
    }
    Some(swc)
}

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

fn items(pairs: &[(&str, &str)]) -> Vec<(Option<String>, Option<String>)> {
    pairs
        .iter()
        .map(|(key, value)| {
            (
                (!key.is_empty()).then(|| key.to_string()),
                Some(value.to_string()),
            )
        })
        .collect()
}

#[test]
fn effect_trigger_items_follow_java_meta_data_rules() {
    // SyntaxTreeEvaluator.processEffectTriggerMetaData: trigger from the
    // `name` item else the first positional item, event from `event`
    // else empty.
    assert_eq!(
        effect_trigger_from_items(&items(&[
            ("name", "resizeEndEffect"),
            ("event", "resizeEnd")
        ])),
        Some(("resizeEndEffect".to_string(), "resizeEnd".to_string())),
    );
    assert_eq!(
        effect_trigger_from_items(&items(&[("", "completeEffect"), ("event", "complete")])),
        Some(("completeEffect".to_string(), "complete".to_string())),
    );
    assert_eq!(
        effect_trigger_from_items(&items(&[("name", "showEffect")])),
        Some(("showEffect".to_string(), String::new())),
    );
    assert_eq!(effect_trigger_from_items(&[]), None);
}

#[test]
fn inheriting_style_items_require_inherit_yes() {
    // StyleEvaluator.processStyle + Styles.isInherit: only
    // inherit="yes" entries register as inheriting styles.
    assert_eq!(
        inheriting_style_from_items(&items(&[("name", "color"), ("inherit", "yes")])),
        Some("color".to_string()),
    );
    assert_eq!(
        inheriting_style_from_items(&items(&[("name", "borderAlpha"), ("inherit", "no")])),
        None,
    );
    assert_eq!(
        inheriting_style_from_items(&items(&[("name", "color")])),
        None,
    );
    assert_eq!(
        inheriting_style_from_items(&items(&[("inherit", "yes")])),
        None,
    );
}

#[test]
fn mx_swc_effect_and_style_metadata_match_framework_sources() {
    // Panel.as [Effect] resize triggers + inheriting
    // footerColors/headerColors; Application.as includes
    // ModalTransparencyStyles.as (modalTransparency* on the class);
    // Button.as declares textSelectedColor inheriting. ProgressBar.as
    // carries completeEffect.
    let Some(swc) = sdk_swc("frameworks/libs/mx.swc", "flex-swc chains: mx.swc") else {
        return;
    };
    let triggers = class_effect_triggers_from_swc(&swc).expect("mx.swc must decode");
    for expected in [
        ("mx.containers.Panel", "resizeEndEffect", "resizeEnd"),
        ("mx.containers.Panel", "resizeStartEffect", "resizeStart"),
        ("mx.controls.ProgressBar", "completeEffect", "complete"),
    ] {
        assert!(
            triggers.iter().any(|entry| {
                entry.0 == expected.0 && entry.1 == expected.1 && entry.2 == expected.2
            }),
            "missing effect trigger {expected:?}",
        );
    }
    let styles = class_inheriting_styles_from_swc(&swc).expect("mx.swc must decode");
    for expected in [
        ("mx.containers.Panel", "footerColors"),
        ("mx.containers.Panel", "headerColors"),
        ("mx.core.Application", "modalTransparency"),
        ("mx.controls.Button", "textSelectedColor"),
    ] {
        assert!(
            styles
                .iter()
                .any(|entry| entry.0 == expected.0 && entry.1 == expected.1),
            "missing inheriting style {expected:?}",
        );
    }
    assert!(
        !styles
            .iter()
            .any(|entry| entry.0 == "mx.containers.Panel" && entry.1 == "cornerRadius"),
        "non-inheriting Panel styles must not register",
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
    let Some(swc) = sdk_swc(
        "frameworks/libs/framework.swc",
        "flex-swc chains: framework.swc",
    ) else {
        return;
    };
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
fn framework_dynamic_classes_are_unsealed_only() {
    // `mx.utils.ObjectProxy` is declared `dynamic` (no sealed flag);
    // sealed framework classes like `mx.core.UIComponent` never
    // appear in the dynamic harvest.
    let Some(swc) = sdk_swc(
        "frameworks/libs/framework.swc",
        "flex-swc chains: framework.swc",
    ) else {
        return;
    };
    let dynamic = dynamic_classes_from_swc(&swc).expect("framework.swc must decode");
    assert!(
        dynamic.contains("mx.utils.ObjectProxy"),
        "ObjectProxy must harvest as dynamic: {dynamic:?}"
    );
    assert!(
        !dynamic.contains("mx.core.UIComponent"),
        "sealed UIComponent must not harvest as dynamic"
    );
}

#[test]
fn playerglobal_sprite_chain_matches_reference() {
    let Some(swc) = sdk_swc(
        "frameworks/libs/player/10.2/playerglobal.swc",
        "flex-swc chains: playerglobal.swc",
    ) else {
        return;
    };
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

#[test]
fn catalog_from_swc_memoizes_per_location() {
    let Some(swc) = sdk_swc(
        "frameworks/libs/player/10.2/playerglobal.swc",
        "catalog_memo",
    ) else {
        return;
    };
    let first = flex_swc::catalog_from_swc(&swc).expect("playerglobal catalog builds");
    let second = flex_swc::catalog_from_swc(&swc).expect("playerglobal catalog builds");
    assert!(
        std::sync::Arc::ptr_eq(&first, &second),
        "second call must serve the process-wide memo, not rebuild"
    );
    assert!(!first.classes().is_empty(), "catalog carries classes");
}

#[test]
fn catalog_cache_dir_resolution_precedence() {
    use std::ffi::OsStr;
    use std::path::{Path, PathBuf};

    use flex_swc::resolve_catalog_cache_dir;

    let os = |value: &'static str| Some(OsStr::new(value));
    let noted = Path::new("/noted");
    // Opt-out wins over every location source.
    for off in ["off", "OFF", "0", "false", "no", " Off "] {
        assert_eq!(
            resolve_catalog_cache_dir(os(off), os("/dir"), Some(noted), os("/xdg"), os("/home")),
            None,
            "{off:?} must disable the disk layer"
        );
    }
    // Explicit dir override wins over noted/XDG/HOME; empty ignored.
    assert_eq!(
        resolve_catalog_cache_dir(None, os("/dir"), Some(noted), os("/xdg"), os("/home")),
        Some(PathBuf::from("/dir"))
    );
    assert_eq!(
        resolve_catalog_cache_dir(None, os(""), Some(noted), os("/xdg"), os("/home")),
        Some(noted.join("catalogs"))
    );
    // Noted incremental root hosts catalogs/ and beats XDG/HOME.
    assert_eq!(
        resolve_catalog_cache_dir(None, None, Some(noted), os("/xdg"), os("/home")),
        Some(noted.join("catalogs"))
    );
    // XDG (absolute only) beats HOME.
    assert_eq!(
        resolve_catalog_cache_dir(None, None, None, os("/xdg"), os("/home")),
        Some(PathBuf::from("/xdg/flex-sdk-rs/catalogs"))
    );
    assert_eq!(
        resolve_catalog_cache_dir(None, None, None, os("relative-xdg"), os("/home")),
        Some(PathBuf::from("/home/.cache/flex-sdk-rs/catalogs")),
        "relative XDG_CACHE_HOME is ignored per the XDG spec"
    );
    // HOME fallback; nothing anywhere disables silently.
    assert_eq!(
        resolve_catalog_cache_dir(None, None, None, None, os("/home")),
        Some(PathBuf::from("/home/.cache/flex-sdk-rs/catalogs"))
    );
    assert_eq!(
        resolve_catalog_cache_dir(None, None, None, None, None),
        None
    );
    assert_eq!(
        resolve_catalog_cache_dir(None, None, None, None, os("")),
        None
    );
    // Non-off values fall through.
    assert_eq!(
        resolve_catalog_cache_dir(os("on"), None, None, None, os("/home")),
        Some(PathBuf::from("/home/.cache/flex-sdk-rs/catalogs"))
    );
}
