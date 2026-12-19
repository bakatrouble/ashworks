//! PreLink tests (public API only).
//!
//! Covers dependency-driven source injection, the version stamp, and the
//! generated-unit batches — private role detection is driven through the
//! public `PreLink::run` entry point and asserted on injected sources.

use flex_compiler_core::{
    CompilationUnit, CompileConfig, CompileError, CompilerContext, CompilerSlot, DependencyPreLink,
    Driver, NullBenchmark, PreLink, PreLinkConfig, Source, SourcePath, SubCompiler, SymbolTable,
    Workflow, codegen::FrameInfo, mime,
};

fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("flex_core_{}_{}", std::process::id(), name));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// Minimal adapter test double that records one definition + one
/// dependency per unit, so the pre-link has something to discover.
struct DepCompiler;

impl SubCompiler for DepCompiler {
    fn name(&self) -> &'static str {
        "dep"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        mime == mime::AS
    }
    fn preprocess(&self, _source: &Source) -> Result<(), CompileError> {
        Ok(())
    }
    fn parse1(
        &self,
        _source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        unit.add_definition("Main".to_string());
        unit.add_dependency("com.example.Foo".to_string());
        Ok(())
    }
    fn parse2(&self, _source: &Source, _unit: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }
    fn analyze(
        &self,
        _source: &Source,
        _pass: u8,
        _unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn generate(
        &self,
        _source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        unit.bytes = Some(vec![1]);
        Ok(())
    }
    fn postprocess(
        &self,
        _source: &Source,
        _unit: &mut CompilationUnit,
    ) -> Result<(), CompileError> {
        Ok(())
    }
}

#[test]
fn dependency_prelink_injects_source_path_hit() {
    let dir = scratch_dir("prelink_inject");
    let target = dir.join("com/example/Foo.as");
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, "package com.example { public class Foo {} }").unwrap();

    let compiler = DepCompiler;
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&compiler as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = DependencyPreLink::new(SourcePath::from_directories(
        vec![dir.to_string_lossy().into_owned()],
        false,
    ));
    let roots = vec![Source::inline("Main.as", mime::AS, "public class Main {}")];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    // Main + injected Foo + version stamp.
    assert_eq!(link.unit_count(), 3);
    assert!(link.units.iter().any(|u| u.source_name.ends_with("Foo.as")));
    assert!(
        link.units
            .iter()
            .any(|u| u.source_name == "_framework_version")
    );
    assert!(link.units.iter().all(|u| u.bytes.is_some()));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn post_run_stamps_exactly_once() {
    let mut pre = DependencyPreLink::new(SourcePath::default());
    let mut units = Vec::new();
    pre.post_run(&mut units);
    pre.post_run(&mut units);
    pre.post_run(&mut units);
    assert_eq!(units.len(), 1, "repeated post_run must not re-stamp");
    assert_eq!(units[0].definitions, vec!["_FrameworkVersion".to_string()]);
    assert!(units[0].workflow.is_done());
    // The stamp carries real ABC (wire header retained as format),
    // never placeholder text; the version class is in the pool.
    let bytes = units[0].bytes.as_ref().expect("stamp ABC");
    assert_eq!(&bytes[..4], &[16, 0, 46, 0], "ABC header");
    abc::UnifiedAbc::round_trip(bytes).expect("stamp ABC round-trips");
    let decoded = abc::structured::decode_abc(bytes).expect("structured decode");
    assert!(
        decoded
            .pool
            .strings
            .iter()
            .any(|b| b.as_slice() == b"_FrameworkVersion"),
        "stamp class name in pool"
    );
    // Negative: a fresh pre-link stamps its own units independently.
    let mut fresh = Vec::new();
    DependencyPreLink::new(SourcePath::default()).post_run(&mut fresh);
    assert_eq!(fresh.len(), 1);
}

#[test]
fn run_is_quiet_without_source_path_hits() {
    let mut sources = vec![Source::inline("Main.as", mime::AS, "x")];
    let mut units = vec![CompilationUnit {
        source_name: "Main.as".into(),
        resolve_state: flex_compiler_core::UnitResolveState::default(),
        workflow: Workflow::default(),
        context: CompilerContext::default(),
        bytes: None,
        definitions: vec!["Main".into()],
        defined_classes: Vec::new(),
        referenced_names: std::collections::HashSet::new(),
        placeholders: Vec::new(),
        interface_first_dep: false,
        implements_interfaces: Vec::new(),
        implements_entry_ordinal: 0,
        class_census: Vec::new(),
        external_classes: std::sync::Arc::default(),
        dependencies: vec!["flash.display.Sprite".into()],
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
        file_private_rank: None,
        file_includes: Vec::new(),
        generated_kind: flex_compiler_core::GeneratedKind::None,
    }];
    let mut pre = DependencyPreLink::new(SourcePath::default());
    assert!(!pre.run(&mut sources, &mut units));
    assert_eq!(sources.len(), 1);
}

pub(super) fn unit_for(name: &str, role: &str, class: &str, bindings: bool) -> CompilationUnit {
    let mut context = CompilerContext::default();
    if role == "mxml" {
        // Hand-built units bypass parse1; record the harvested
        // `[Frame(factoryClass)]` value the census would report for
        // the framework loader classes.
        let factory = match class {
            "Application" => "mx.managers.SystemManager",
            "Module" => "mx.core.FlexModuleFactory",
            _ => "",
        };
        context.set("mxml.frame_factory", factory);
        context.set("mxml.class", class);
        if bindings {
            context.set("mxml.has_bindings", "true");
        }
    }
    CompilationUnit {
        source_name: name.into(),
        resolve_state: flex_compiler_core::UnitResolveState::default(),
        workflow: Workflow::default(),
        context,
        bytes: None,
        definitions: vec![],
        defined_classes: Vec::new(),
        referenced_names: std::collections::HashSet::new(),
        placeholders: Vec::new(),
        interface_first_dep: false,
        implements_interfaces: Vec::new(),
        implements_entry_ordinal: 0,
        class_census: Vec::new(),
        external_classes: std::sync::Arc::default(),
        dependencies: vec![],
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
        file_private_rank: None,
        file_includes: Vec::new(),
        generated_kind: flex_compiler_core::GeneratedKind::None,
    }
}

#[test]
fn find_main_prefers_loader_roots() {
    // Loader root wins over an earlier component, even in odd order.
    let mut sources = vec![
        Source::inline("VBox.mxml", mime::MXML, "<mx:VBox/>"),
        Source::inline("App.mxml", mime::MXML, "<s:Application/>"),
    ];
    let mut units = vec![
        unit_for("VBox.mxml", "mxml", "VBox", false),
        unit_for("App.mxml", "mxml", "Application", false),
    ];
    let mut pre = DependencyPreLink::new(SourcePath::default());
    assert!(pre.run(&mut sources, &mut units));
    let names: Vec<&str> = sources[2..].iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "_Application_Styles.as",
            "_Application_FlexInit-generated.as",
            "_Application_mx_managers_SystemManager.as",
        ]
    );
    assert!(names.iter().all(|n| !n.contains("VBox")), "{names:?}");
}

/// A renamed factory class from `[Frame(factoryClass)]` metadata wins
/// over the root tag name: a `VBox`-named root whose superclass
/// census row names `com.example.MyFactory` generates that loader.
#[test]
fn find_main_loader_follows_frame_factory_metadata() {
    let mut sources = vec![Source::inline("Renamed.mxml", mime::MXML, "<mx:VBox/>")];
    let mut unit = unit_for("Renamed.mxml", "mxml", "VBox", false);
    unit.context
        .set("mxml.frame_factory", "com.example.MyFactory");
    let mut units = vec![unit];
    let mut pre = DependencyPreLink::new(SourcePath::default());
    assert!(pre.run(&mut sources, &mut units));
    let names: Vec<&str> = sources[1..].iter().map(|s| s.name.as_str()).collect();
    assert!(
        names.iter().any(|n| n.contains("com_example_MyFactory")),
        "loader must extend the metadata factory class: {names:?}"
    );
}

#[test]
fn find_main_skips_generated_sources() {
    let mut sources = vec![
        Source::inline("App.mxml", mime::MXML, "<s:Application/>"),
        Source::generated("_App_Styles.as", "code"),
    ];
    let mut units = vec![unit_for("App.mxml", "mxml", "Application", false)];
    let mut pre = DependencyPreLink::new(SourcePath::default());
    assert!(pre.run(&mut sources, &mut units));
    let names: Vec<&str> = sources[2..].iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "_Application_Styles.as",
            "_Application_FlexInit-generated.as",
            "_Application_mx_managers_SystemManager.as",
        ]
    );
}

#[test]
fn generated_batch_names_match_reference_shapes() {
    let mut sources = vec![Source::inline("Test.mxml", mime::MXML, "<s:Application/>")];
    let mut app = unit_for("Test.mxml", "mxml", "Application", false);
    app.context.set("mxml.class", "Test");
    let mut units = vec![app];
    let mut pre = DependencyPreLink::new(SourcePath::default());
    assert!(pre.run(&mut sources, &mut units));
    let names: Vec<&str> = sources[1..].iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "_Test_Styles.as",
            "_Test_FlexInit-generated.as",
            "_Test_mx_managers_SystemManager.as",
        ]
    );
    // Every emitted source parses (analyzer/ABC covered by the
    // integration tests over the real adapters).
    for source in &sources[1..] {
        let code = source.load_text().expect("generated text");
        assert!(asc_frontend::parser::parse(&code).is_ok(), "{code}");
    }
}

#[test]
fn generated_batch_css_has_no_flex_init() {
    let mut sources = vec![Source::inline(
        "spark_cobalt.css",
        mime::CSS,
        "mx|Button {}",
    )];
    let mut units = vec![unit_for("spark_cobalt.css", "css", "", false)];
    let mut pre = DependencyPreLink::new(SourcePath::default());
    assert!(pre.run(&mut sources, &mut units));
    let names: Vec<&str> = sources[1..].iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "_spark_cobalt_Styles.as",
            "spark_cobalt_mx_core_FlexModuleFactory.as",
        ]
    );
}

#[test]
fn generated_batch_frames_flow_into_loader() {
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_config(PreLinkConfig {
        frames: vec![FrameInfo::new("Second", vec!["Other".into()])],
        ..PreLinkConfig::default()
    });
    let mut sources = vec![Source::inline("Test.mxml", mime::MXML, "<s:Application/>")];
    let mut app = unit_for("Test.mxml", "mxml", "Application", false);
    app.context.set("mxml.class", "Test");
    let mut units = vec![app];
    assert!(pre.run(&mut sources, &mut units));
    let loader = sources[1..]
        .iter()
        .find(|s| s.name == "_Test_mx_managers_SystemManager.as")
        .expect("loader unit");
    let code = loader.load_text().expect("generated text");
    assert!(code.contains("frames: {\"Second\": \"Other\"}"), "{code}");
}

#[test]
fn find_main_prefers_as_over_staged_theme_css() {
    // AS targets (basic-loader style) must not be hijacked by the
    // staged theme stylesheet: no generated batch, so `run` stays quiet.
    let mut sources = vec![
        Source::inline("Main.as", mime::AS, "public class Main {}"),
        Source::inline("spark.css", mime::CSS, "mx|Button {}"),
    ];
    let mut units = vec![
        unit_for("Main.as", "as", "", false),
        unit_for("spark.css", "css", "", false),
    ];
    let mut pre = DependencyPreLink::new(SourcePath::default());
    assert!(!pre.run(&mut sources, &mut units));
    assert_eq!(sources.len(), 2);
}
