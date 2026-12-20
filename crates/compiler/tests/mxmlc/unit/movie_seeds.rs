//! Frame-seed ordering (batch 1 of `plan-parity-phaseout.md`):
//! `unit.extra_classes` seed in recorded order. The reference seeded
//! them in Java `HashSet<Name>` bucket order at capacity 16; that
//! tiebreak was incidental — seed membership and the traverse
//! prereq-first visit are the functional requirements.

use flex_compiler::mxmlc::movie::frame_claims::frame_seeds;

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
fn app_seeds_extras_in_recorded_order() {
    for (definition, extras) in [
        ("SvcApp", ["_SvcApp_FlexInit", "_SvcApp_Styles"]),
        ("MetaApp", ["_MetaApp_FlexInit", "_MetaApp_Styles"]),
        ("Main", ["_Main_FlexInit", "_Main_Styles"]),
    ] {
        let unit = root_unit(&[definition], &extras);
        assert_eq!(
            app_extras(&unit),
            extras,
            "seeds follow the recorded extra_classes order"
        );
        assert_eq!(unit.extra_classes, extras);
    }
}

#[test]
fn loader_seeds_extras_in_recorded_order_too() {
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
            "_SvcApp_FlexInit",
            "_SvcApp_Styles"
        ]
    );
}

#[test]
fn packaged_extras_keep_recorded_order() {
    let unit = root_unit(&["Main"], &["_Alpha_FlexInit", "com.example.Foo"]);
    assert_eq!(app_extras(&unit), ["_Alpha_FlexInit", "com.example.Foo"]);
}
