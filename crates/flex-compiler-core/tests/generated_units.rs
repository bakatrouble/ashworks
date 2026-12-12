//! Generated units through the real driver: PreLink-injected sources compile
//! via the ASC adapter into real ABC, and the link handoff carries the
//! script names the blessed link-reports list (FlexInit, loader subclass,
//! Styles, bundle info, watcher setup, resource module).
//!
//! Hermetic (no SDK): the generated sources are self-contained and pass
//! `analyze` with zero errors even with an empty symbol table (verified by
//! construction — see the module docs in `src/generated.rs`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_compiler_core::{
    AscAdapter, CompileConfig, CompilerSlot, CssAdapter, DependencyPreLink, Driver, MxmlAdapter,
    NullBenchmark, PreLinkConfig, Source, SourcePath, SubCompiler, SwcAdapter, SymbolTable,
};

fn compile(roots: Vec<Source>, pre_link: &mut DependencyPreLink) -> flex_compiler_core::LinkInput {
    compile_with_mxml(roots, pre_link, MxmlAdapter::new())
}

fn compile_with_mxml(
    roots: Vec<Source>,
    pre_link: &mut DependencyPreLink,
    mxml: MxmlAdapter,
) -> flex_compiler_core::LinkInput {
    let (asc, css, swc) = (AscAdapter::new(), CssAdapter::new(), SwcAdapter::new());
    // Leak the adapters so the driver can borrow them with one lifetime.
    let leaked: &'static (AscAdapter, MxmlAdapter, CssAdapter, SwcAdapter) =
        Box::leak(Box::new((asc, mxml, css, swc)));
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![
            &leaked.0 as &dyn SubCompiler,
            &leaked.1,
            &leaked.3,
            &leaked.2,
        ],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    // Slot sanity: WebTierAPI order is preserved by construction order.
    assert_eq!(leaked.0.slot(), CompilerSlot::Asc);
    driver
        .compile(roots, &mut symbols, pre_link)
        .expect("compile")
}

fn script_names(input: &flex_compiler_core::LinkInput) -> Vec<&str> {
    input.units.iter().map(|u| u.source_name.as_str()).collect()
}

fn abc_ok(input: &flex_compiler_core::LinkInput, name: &str) {
    let unit = input
        .units
        .iter()
        .find(|u| u.source_name == name)
        .unwrap_or_else(|| panic!("missing unit {name} in {:?}", script_names(input)));
    let bytes = unit.bytes.as_ref().expect("generated unit has ABC bytes");
    assert_eq!(&bytes[..4], &[16, 0, 46, 0], "ABC header for {name}");
    abc::AbcFile::round_trip(bytes).expect("generated ABC round-trips");
}

const APP_MXML: &str = r#"<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
  <s:Button id="go" label="Go"/>
</s:Application>"#;

const COMPONENT_MXML: &str = r#"<mx:VBox xmlns:mx="http://www.adobe.com/2006/mxml">
  <mx:Button id="go" label="Go"/>
</mx:VBox>"#;

const BINDING_MXML: &str = r#"<s:SkinnableContainer xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
  <fx:Script><![CDATA[
    [Bindable] public var name:String = "x";
  ]]></fx:Script>
  <s:Label text="{name}"/>
</s:SkinnableContainer>"#;

#[test]
fn app_root_gains_flexinit_styles_and_system_manager() {
    let mut pre = DependencyPreLink::new(SourcePath::default());
    let input = compile(
        vec![Source::inline(
            "HelloWorld.mxml",
            flex_compiler_core::mime::MXML,
            APP_MXML,
        )],
        &mut pre,
    );
    let names = script_names(&input);
    assert!(names.contains(&"HelloWorld.mxml"), "{names:?}");
    assert!(
        names.contains(&"_HelloWorld_FlexInit-generated.as"),
        "{names:?}"
    );
    assert!(names.contains(&"_HelloWorld_Styles.as"), "{names:?}");
    assert!(
        names.contains(&"_HelloWorld_mx_managers_SystemManager.as"),
        "{names:?}"
    );
    assert!(
        !names.contains(&flex_compiler_core::generated::BUNDLE_INFO_SOURCE),
        "loader roots fold bundles into the loader info: {names:?}"
    );
    for name in [
        "_HelloWorld_FlexInit-generated.as",
        "_HelloWorld_Styles.as",
        "_HelloWorld_mx_managers_SystemManager.as",
    ] {
        abc_ok(&input, name);
    }
    // Loader defines the loader class; FlexInit defines the mixin class.
    // (`generated_text` is the lowered-skeleton diagnostic render, not the
    // source — content shape is covered by `generated::tests`.)
    let loader = input
        .units
        .iter()
        .find(|u| u.source_name == "_HelloWorld_mx_managers_SystemManager.as")
        .unwrap();
    assert!(
        loader
            .definitions
            .contains(&"_HelloWorld_mx_managers_SystemManager".to_string()),
        "{:?}",
        loader.definitions
    );
    for (name, def) in [
        ("_HelloWorld_FlexInit-generated.as", "_HelloWorld_FlexInit"),
        ("_HelloWorld_Styles.as", "_HelloWorld_Styles"),
    ] {
        let unit = input.units.iter().find(|u| u.source_name == name).unwrap();
        assert!(
            unit.definitions.contains(&def.to_string()),
            "{name}: {:?}",
            unit.definitions
        );
    }
}

#[test]
fn component_root_gains_bundle_info_and_watcher_with_bindings() {
    let mut pre = DependencyPreLink::new(SourcePath::default());
    let input = compile(
        vec![Source::inline(
            "ButtonTests.mxml",
            flex_compiler_core::mime::MXML,
            COMPONENT_MXML,
        )],
        &mut pre,
    );
    let names = script_names(&input);
    assert!(
        names.contains(&flex_compiler_core::generated::BUNDLE_INFO_SOURCE),
        "{names:?}"
    );
    abc_ok(&input, flex_compiler_core::generated::BUNDLE_INFO_SOURCE);
    assert!(
        !names.iter().any(|n| n.contains("WatcherSetupUtil")),
        "no bindings, no watcher: {names:?}"
    );

    let mut pre = DependencyPreLink::new(SourcePath::default());
    let input = compile(
        vec![Source::inline(
            "ComboBoxTests.mxml",
            flex_compiler_core::mime::MXML,
            BINDING_MXML,
        )],
        &mut pre,
    );
    let names = script_names(&input);
    assert!(
        names.contains(&"_ComboBoxTestsWatcherSetupUtil.as"),
        "{names:?}"
    );
    abc_ok(&input, "_ComboBoxTestsWatcherSetupUtil.as");
}

#[test]
fn css_root_gains_factory_and_styles() {
    let mut pre = DependencyPreLink::new(SourcePath::default());
    let input = compile(
        vec![Source::inline(
            "BasicTests.css",
            flex_compiler_core::mime::CSS,
            "@namespace mx \"library://ns.adobe.com/flex/mx\";\nmx|Button { color: #ffffff; }",
        )],
        &mut pre,
    );
    let names = script_names(&input);
    assert!(
        names.contains(&"BasicTests_mx_core_FlexModuleFactory.as"),
        "{names:?}"
    );
    assert!(names.contains(&"_BasicTests_Styles.as"), "{names:?}");
    abc_ok(&input, "BasicTests_mx_core_FlexModuleFactory.as");
    abc_ok(&input, "_BasicTests_Styles.as");
    let factory = input
        .units
        .iter()
        .find(|u| u.source_name == "BasicTests_mx_core_FlexModuleFactory.as")
        .unwrap();
    assert!(
        factory
            .definitions
            .contains(&"BasicTests_mx_core_FlexModuleFactory".to_string()),
        "{:?}",
        factory.definitions
    );
}

#[test]
fn as_root_gains_no_generated_units() {
    let mut pre = DependencyPreLink::new(SourcePath::default());
    let input = compile(
        vec![Source::inline(
            "Main.as",
            flex_compiler_core::mime::AS,
            "package { public class Main {} }",
        )],
        &mut pre,
    );
    let names = script_names(&input);
    // Only the root plus the version stamp.
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names.contains(&"Main.as"), "{names:?}");
}

#[test]
fn frame_loader_flag_gates_loader_only() {
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_config(PreLinkConfig {
        generate_frame_loader: false,
        ..PreLinkConfig::default()
    });
    let input = compile(
        vec![Source::inline(
            "HelloWorld.mxml",
            flex_compiler_core::mime::MXML,
            APP_MXML,
        )],
        &mut pre,
    );
    let names = script_names(&input);
    assert!(names.contains(&"_HelloWorld_Styles.as"), "{names:?}");
    assert!(
        names.contains(&"_HelloWorld_FlexInit-generated.as"),
        "{names:?}"
    );
    assert!(
        !names.contains(&"_HelloWorld_mx_managers_SystemManager.as"),
        "{names:?}"
    );
}

#[test]
fn frames_config_surfaces_in_loader_info() {
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_config(PreLinkConfig {
        frames: vec![flex_compiler_core::generated::FrameInfo::new(
            "Second",
            vec!["Other".to_string()],
        )],
        ..PreLinkConfig::default()
    });
    let input = compile(
        vec![Source::inline(
            "HelloWorld.mxml",
            flex_compiler_core::mime::MXML,
            APP_MXML,
        )],
        &mut pre,
    );
    let loader = input
        .units
        .iter()
        .find(|u| u.source_name == "_HelloWorld_mx_managers_SystemManager.as")
        .unwrap();
    // Content shape (the `frames` map) is covered by `generated::tests`;
    // here the unit must exist with real ABC.
    abc_ok(&input, "_HelloWorld_mx_managers_SystemManager.as");
    assert!(
        loader
            .definitions
            .contains(&"_HelloWorld_mx_managers_SystemManager".to_string()),
        "{:?}",
        loader.definitions
    );
}

#[test]
fn keep_generated_writes_save_generated_names() {
    let dir = std::env::temp_dir().join(format!("flex_core_keep_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = PreLinkConfig {
        keep_generated: true,
        generated_dir: Some(dir.clone()),
        ..PreLinkConfig::default()
    };
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_config(config.clone());
    compile_with_mxml(
        vec![Source::inline(
            "HelloWorld.mxml",
            flex_compiler_core::mime::MXML,
            APP_MXML,
        )],
        &mut pre,
        MxmlAdapter::new().with_keep_generated(config),
    );
    // Loader sources pass through saveGenerated (.as → -generated.as);
    // styles keep their link names; the MXML adapter writes the main
    // implementation and interface sources.
    assert!(
        dir.join("_HelloWorld_mx_managers_SystemManager-generated.as")
            .is_file()
    );
    assert!(dir.join("_HelloWorld_FlexInit-generated.as").is_file());
    assert!(dir.join("_HelloWorld_Styles.as").is_file());
    assert!(dir.join("HelloWorld-generated.as").is_file());
    assert!(dir.join("HelloWorld-interface.as").is_file());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn keep_generated_off_writes_nothing() {
    let dir = std::env::temp_dir().join(format!("flex_core_nokeep_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = PreLinkConfig {
        keep_generated: false,
        generated_dir: Some(dir.clone()),
        ..PreLinkConfig::default()
    };
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_config(config.clone());
    compile_with_mxml(
        vec![Source::inline(
            "HelloWorld.mxml",
            flex_compiler_core::mime::MXML,
            APP_MXML,
        )],
        &mut pre,
        MxmlAdapter::new().with_keep_generated(config),
    );
    for name in [
        "HelloWorld-generated.as",
        "HelloWorld-interface.as",
        "_HelloWorld_FlexInit-generated.as",
        "_HelloWorld_Styles.as",
        "_HelloWorld_mx_managers_SystemManager-generated.as",
    ] {
        assert!(!dir.join(name).exists(), "{name} written with flag off");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn resource_module_config_emits_module_unit() {
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_config(PreLinkConfig {
        include_resource_bundles: vec!["core".to_string()],
        ..PreLinkConfig::default()
    });
    let input = compile(
        vec![Source::inline(
            "ButtonTests.mxml",
            flex_compiler_core::mime::MXML,
            COMPONENT_MXML,
        )],
        &mut pre,
    );
    let names = script_names(&input);
    assert!(names.contains(&"GeneratedResourceModule.as"), "{names:?}");
    abc_ok(&input, "GeneratedResourceModule.as");
}
