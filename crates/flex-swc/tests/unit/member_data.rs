//! Real-SWC member-return harvest (`member_data.rs`): trait method
//! indices address `abc.methods` directly (0-based), with no `-1`.

use flex_swc::{member_data_from_swc, member_tables_from_swc};

#[test]
fn uicomponent_getter_returns_use_direct_method_index() {
    // `mx.core.UIComponent` declares adjacent getter traits:
    // `resourceManager` (method 98, IResourceManager) immediately
    // followed by `styleManager` (method 99, IStyleManager2). The old
    // `(method_idx - 1)` lookup read resourceManager's method_info for
    // the styleManager trait, reporting IResourceManager for both.
    let flex_home = std::env::var("FLEX_HOME")
        .unwrap_or_else(|_| "/home/user/Applications/apache-flex-sdk-4.16.1-bin".to_string());
    let swc = std::path::PathBuf::from(flex_home).join("frameworks/libs/framework.swc");
    if !swc.is_file() {
        eprintln!("SKIP uicomponent_getter_returns_use_direct_method_index: framework.swc missing");
        return;
    }
    let (returns, _implements) = member_data_from_swc(&swc).expect("framework.swc must decode");
    let ui = returns
        .get("mx.core.UIComponent")
        .expect("UIComponent must be harvested");
    assert_eq!(
        ui.get("resourceManager").map(String::as_str),
        Some("IResourceManager"),
        "method 98 keeps its own return type",
    );
    assert_eq!(
        ui.get("styleManager").map(String::as_str),
        Some("IStyleManager2"),
        "method 99 must not inherit method 98's return type",
    );
}

#[test]
fn playerglobal_split_tables_separate_instance_and_statics() {
    // Split harvest: sealed `String` keeps instance/static
    // traits apart; unsealed `Array` lands in the dynamic set.
    let flex_home = std::env::var("FLEX_HOME")
        .unwrap_or_else(|_| "/home/user/Applications/apache-flex-sdk-4.16.1-bin".to_string());
    let swc =
        std::path::PathBuf::from(flex_home).join("frameworks/libs/player/27.0/playerglobal.swc");
    if !swc.is_file() {
        eprintln!(
            "SKIP playerglobal_split_tables_separate_instance_and_statics: playerglobal.swc missing"
        );
        return;
    }
    let tables = member_tables_from_swc(&swc).expect("playerglobal must decode");
    assert!(!tables.dynamic.contains("String"));
    assert!(tables.dynamic.contains("Array"));
    let string_instance = tables
        .instance
        .get("String")
        .expect("String instance traits");
    assert_eq!(
        string_instance
            .get("charAt")
            .map(|m| m.return_type.as_str()),
        Some("String")
    );
    assert_eq!(
        string_instance
            .get("length")
            .map(|m| m.return_type.as_str()),
        Some("int")
    );
    assert!(!string_instance.contains_key("fromCharCode"));
    let string_statics = tables.statics.get("String").expect("String static traits");
    assert!(string_statics.contains_key("fromCharCode"));
    assert!(!string_statics.contains_key("charAt"));
    assert_eq!(
        tables.supers.get("String").map(String::as_str),
        Some("Object")
    );
    let vector = tables
        .instance
        .get("__AS3__.vec.Vector$object")
        .expect("Vector$object instance traits");
    assert_eq!(
        vector.get("push").map(|m| m.return_type.as_str()),
        Some("uint")
    );
    assert_eq!(vector.get("pop").map(|m| m.return_type.as_str()), Some("*"));
}
