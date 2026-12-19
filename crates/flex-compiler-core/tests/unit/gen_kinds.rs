//! Generated-unit kind plumbing: debuggability/verbatim flags come
//! from the creation-site [`GeneratedKind`] (Java `Source` ctor
//! sites), never from source-name substrings. The name-fake cases
//! below invert name and kind both ways — the pre-kind name rules
//! would have decided them the other way.

use flex_compiler_core::{
    AscAdapter, CompilationUnit, CompileConfig, CompilerContext, DependencyPreLink, Driver,
    GeneratedKind, NullBenchmark, PreLink, PreLinkConfig, Source, SourcePath, SubCompiler,
    SymbolTable, UnitEmbedClass, Workflow, mime,
};

fn blank_unit(name: &str) -> CompilationUnit {
    let mut unit = CompilationUnit {
        source_name: name.into(),
        resolve_state: flex_compiler_core::UnitResolveState::default(),
        workflow: Workflow::default(),
        context: CompilerContext::default(),
        bytes: None,
        definitions: Vec::new(),
        defined_classes: Vec::new(),
        referenced_names: std::collections::HashSet::new(),
        placeholders: Vec::new(),
        interface_first_dep: false,
        implements_interfaces: Vec::new(),
        implements_entry_ordinal: 0,
        class_census: Vec::new(),
        external_classes: std::sync::Arc::default(),
        dependencies: Vec::new(),
        dependency_kinds: Vec::new(),
        generated_text: None,
        diags: flex_compiler_core::Diags::default(),
        mixins: Vec::new(),
        extra_classes: Vec::new(),
        resource_bundle_history: Vec::new(),
        licensed_class_reqs: Vec::new(),
        resource_bundles: Vec::new(),
        assets: Vec::new(),
        embeds: Vec::new(),
        embed_classes: Vec::new(),
        mxml_components: Vec::new(),
        mxml_known_defs: Vec::new(),
        parse_probes: Vec::new(),
        generated_kind: GeneratedKind::None,
        file_private_rank: None,
        file_includes: Vec::new(),
    };
    unit.context.set("mxml.class", "Test");
    unit
}

fn mxml_unit(name: &str, root_local: &str, bindings: bool) -> CompilationUnit {
    let mut unit = blank_unit(name);
    unit.context.set("mxml.root_local", root_local);
    // Loader roots are decided by the harvested [Frame(factoryClass)]
    // metadata (as parse1 records it for Application roots).
    if root_local == "Application" {
        unit.context
            .set("mxml.frame_factory", "mx.managers.SystemManager");
    }
    if bindings {
        unit.context.set("mxml.has_bindings", "true");
    }
    unit
}

#[test]
fn kind_flags_ignore_misleading_names() {
    // Innocuous names, decisive kinds (Java creation sites:
    // `PreLink.java:1071/2661`, `StylesContainer.java:696`).
    for kind in [
        GeneratedKind::FlexInit,
        GeneratedKind::Styles,
        GeneratedKind::BundleInfo,
        GeneratedKind::CssEmbedAsset,
        GeneratedKind::FontEmbedAsset,
    ] {
        let source = Source::generated_with_kind("plain.as", "package {}", kind);
        assert!(!source.is_debuggable, "{kind:?} must be non-debuggable");
        assert_eq!(source.generated_kind, kind);
    }
    // Loader/factory kinds keep the verbatim bare DebugFile name
    // (`PreLink.java:1243` + `Source.java:64-68`).
    for kind in [
        GeneratedKind::SystemManagerLoader,
        GeneratedKind::ModuleFactoryLoader,
    ] {
        let source = Source::generated_with_kind("plain.as", "package {}", kind);
        assert!(source.is_debuggable, "{kind:?} stays debuggable");
        assert!(source.debug_file_verbatim, "{kind:?} keeps verbatim name");
    }
    // Decisive names, inert kinds: nothing fires (fail-before).
    let fake = Source::generated_with_kind(
        "_X_FlexInit-generated.as",
        "package {}",
        GeneratedKind::OtherGenerated,
    );
    assert!(fake.is_debuggable, "name alone must not flip debuggability");
    let fake =
        Source::generated_with_kind("_X_Styles.as", "package {}", GeneratedKind::OtherGenerated);
    assert!(fake.is_debuggable, "name alone must not flip debuggability");
    let fake = Source::generated_with_kind(
        "_X_mx_managers_SystemManager.as",
        "package {}",
        GeneratedKind::OtherGenerated,
    );
    assert!(
        !fake.debug_file_verbatim,
        "name alone must not set verbatim DebugFile"
    );
    let fake = Source::generated_with_kind(
        "_class_embed_css_Fake.as",
        "package {}",
        GeneratedKind::EmbedAsset,
    );
    assert!(fake.is_debuggable, "embed name alone must not flip flags");
}

#[test]
fn mxml_app_batch_stamps_kinds_and_flags() {
    let mut sources = vec![Source::inline("Test.mxml", mime::MXML, "<s:Application/>")];
    let mut units = vec![mxml_unit("Test.mxml", "Application", true)];
    let mut pre = DependencyPreLink::new(SourcePath::default());
    assert!(pre.run(&mut sources, &mut units));
    let by_name: std::collections::HashMap<&str, &Source> =
        sources[1..].iter().map(|s| (s.name.as_str(), s)).collect();
    let styles = by_name["_Test_Styles.as"];
    assert_eq!(styles.generated_kind, GeneratedKind::Styles);
    assert!(!styles.is_debuggable);
    let flex_init = by_name["_Test_FlexInit-generated.as"];
    assert_eq!(flex_init.generated_kind, GeneratedKind::FlexInit);
    assert!(!flex_init.is_debuggable);
    let loader = by_name["_Test_mx_managers_SystemManager.as"];
    assert_eq!(loader.generated_kind, GeneratedKind::SystemManagerLoader);
    assert!(loader.is_debuggable && loader.debug_file_verbatim);
    let watcher = by_name["_TestWatcherSetupUtil.as"];
    assert_eq!(watcher.generated_kind, GeneratedKind::WatcherSetup);
    assert!(watcher.is_debuggable, "watcher keeps the port default");
}

#[test]
fn css_batch_stamps_factory_kind() {
    let mut sources = vec![Source::inline("theme.css", mime::CSS, "mx|Button {}")];
    let mut units = vec![blank_unit("theme.css")];
    let mut pre = DependencyPreLink::new(SourcePath::default());
    assert!(pre.run(&mut sources, &mut units));
    let factory = sources
        .iter()
        .find(|s| s.generated_kind == GeneratedKind::ModuleFactoryLoader)
        .expect("factory unit");
    assert!(factory.is_debuggable && factory.debug_file_verbatim);
    let styles = sources
        .iter()
        .find(|s| s.generated_kind == GeneratedKind::Styles)
        .expect("styles unit");
    assert!(!styles.is_debuggable);
}

#[test]
fn component_batch_stamps_bundle_info_kind() {
    let mut sources = vec![Source::inline("Widget.mxml", mime::MXML, "<s:Group/>")];
    let mut units = vec![mxml_unit("Widget.mxml", "Group", false)];
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_config(PreLinkConfig {
        locales: vec!["en_US".to_string()],
        ..PreLinkConfig::default()
    });
    assert!(pre.run(&mut sources, &mut units));
    let bundle = sources
        .iter()
        .find(|s| s.generated_kind == GeneratedKind::BundleInfo)
        .expect("bundle info unit");
    assert!(!bundle.is_debuggable);
}

#[test]
fn embed_class_loop_carries_recorded_kind() {
    // The prelink embed loop stamps the kind recorded at generation
    // (flex-as3 `EmbedExtension` via `record_embeds`): a CSS carrier
    // under an innocuous name is non-debuggable, a plain asset under
    // a CSS-looking name keeps the default (fail-before inverted).
    let mut unit = blank_unit("Main.as");
    unit.embed_classes = vec![
        UnitEmbedClass {
            qname: "com.example.Plain".to_string(),
            code: "package com.example { public class Plain {} }".to_string(),
            kind: GeneratedKind::CssEmbedAsset,
        },
        UnitEmbedClass {
            qname: "_class_embed_css_Fake".to_string(),
            code: "package { public class _class_embed_css_Fake {} }".to_string(),
            kind: GeneratedKind::EmbedAsset,
        },
    ];
    let mut sources = vec![Source::inline("Main.as", mime::AS, "package {}")];
    let mut units = vec![unit];
    let mut pre = DependencyPreLink::new(SourcePath::default());
    assert!(pre.run(&mut sources, &mut units));
    let plain = sources
        .iter()
        .find(|s| s.name == "com/example/Plain.as")
        .expect("css carrier unit");
    assert_eq!(plain.generated_kind, GeneratedKind::CssEmbedAsset);
    assert!(!plain.is_debuggable);
    let fake = sources
        .iter()
        .find(|s| s.name == "_class_embed_css_Fake.as")
        .expect("plain asset unit");
    assert_eq!(fake.generated_kind, GeneratedKind::EmbedAsset);
    assert!(fake.is_debuggable);
}

#[test]
fn unit_kind_propagates_from_source_through_driver() {
    let asc = AscAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = flex_compiler_core::NoPreLink;
    let source = Source::generated_with_kind(
        "whatever.as",
        "package { public class Whatever {} }",
        GeneratedKind::Styles,
    );
    let link = driver
        .compile(vec![source], &mut symbols, &mut pre)
        .expect("compile");
    assert_eq!(link.units[0].generated_kind, GeneratedKind::Styles);
}

#[test]
fn frame_factory_class_is_not_an_extra_class() {
    // Java `SyntaxTreeEvaluator.processFrameMetaData`
    // (`SyntaxTreeEvaluator.java:571-582`): `factoryClass` sets
    // `unit.loaderClass`, only `extraClass` joins `extraClasses`.
    let mut unit = blank_unit("App.as");
    unit.record_frame_metadata(
        "[Frame(factoryClass=\"mx.managers.SystemManager\", extraClass=\"mx.core.FlexInit\")] public class App {}",
    );
    assert_eq!(unit.extra_classes, ["mx.core.FlexInit"]);
}
