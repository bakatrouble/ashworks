//! Frame-seed ordering: `unit.extraClasses` seeding follows Java
//! `HashSet<Name>` iteration (JDK8 buckets at capacity 16), not the
//! recorded `[FlexInit, Styles]` order. Bucket expectations verified
//! against reference frame-2 instance order (SvcApp seeds Styles
//! first; MetaApp/Main seed FlexInit first).

use mxmlc_cli::movie::frame_claims::frame_seeds;

fn root_unit(definitions: &[&str], extra_classes: &[&str]) -> flex_linker::LinkUnit {
    let mut unit = flex_linker::LinkUnit::new("unit.as", definitions, Vec::new(), true);
    unit.extra_classes = extra_classes
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    unit
}

fn app_extras(unit: &flex_linker::LinkUnit) -> Vec<String> {
    let (loader, app) = frame_seeds(std::slice::from_ref(unit), &[], None, &[], &[]);
    assert!(loader.is_empty());
    app[unit.definitions.len()..].to_vec()
}

#[test]
fn svcapp_seeds_styles_before_flexinit() {
    // `_SvcApp_Styles` bucket 2 < `_SvcApp_FlexInit` bucket 13: the
    // recording order flips at seed time only.
    let unit = root_unit(&["SvcApp"], &["_SvcApp_FlexInit", "_SvcApp_Styles"]);
    assert_eq!(
        app_extras(&unit),
        ["_SvcApp_Styles", "_SvcApp_FlexInit"],
        "recorded order untouched, seeds reordered"
    );
    assert_eq!(unit.extra_classes, ["_SvcApp_FlexInit", "_SvcApp_Styles"]);
}

#[test]
fn metaapp_and_main_keep_flexinit_first() {
    // MetaApp: FlexInit bucket 2 < Styles bucket 5; Main: 2 < 3 —
    // recording order already matches the bucket walk.
    let meta = root_unit(&["MetaApp"], &["_MetaApp_FlexInit", "_MetaApp_Styles"]);
    assert_eq!(app_extras(&meta), ["_MetaApp_FlexInit", "_MetaApp_Styles"]);
    let main = root_unit(&["Main"], &["_Main_FlexInit", "_Main_Styles"]);
    assert_eq!(app_extras(&main), ["_Main_FlexInit", "_Main_Styles"]);
}

#[test]
fn loader_seeds_reorder_extras_the_same_way() {
    let unit = root_unit(&["SvcApp"], &["_SvcApp_FlexInit", "_SvcApp_Styles"]);
    let (loader, _app) = frame_seeds(
        &[unit],
        &[],
        Some("_SvcApp_mx_managers_SystemManager"),
        &[],
        &[0],
    );
    assert_eq!(
        loader,
        [
            "_SvcApp_mx_managers_SystemManager",
            "_SvcApp_Styles",
            "_SvcApp_FlexInit"
        ]
    );
}

#[test]
fn packaged_extras_hash_as_qnames_not_dotted_strings() {
    // `com.example.Foo` as a Java QName (`com.example` ^ `Foo`) buckets
    // at 13, below `_Alpha_FlexInit` (14); hashing the dotted string
    // whole would bucket it at 15 and keep the recorded order.
    let unit = root_unit(&["Main"], &["_Alpha_FlexInit", "com.example.Foo"]);
    assert_eq!(app_extras(&unit), ["com.example.Foo", "_Alpha_FlexInit"]);
}
