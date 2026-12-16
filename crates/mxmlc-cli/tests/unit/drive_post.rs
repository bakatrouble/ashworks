//! Post-driver diagnostic block formatting (compat30 blank-line pin).
//!
//! The reference `DependencyWalker` emits each `Error:` line as its own
//! block, i.e. followed by a blank line. The diagnostic bodies and the
//! error count (which is the exit code) are unchanged — only the block
//! separator is exercised here.

use mxmlc_cli::cli::drive_post::render_post_diagnostic_blocks;

#[test]
fn post_diagnostics_are_separate_blank_line_blocks() {
    let errors = vec![
        "App.mxml: Error: first diagnostic".to_string(),
        "App.mxml: Error: second diagnostic".to_string(),
    ];
    assert_eq!(
        render_post_diagnostic_blocks(&errors),
        "App.mxml: Error: first diagnostic\n\nApp.mxml: Error: second diagnostic\n\n"
    );
}

#[test]
fn post_diagnostics_keep_bodies_and_count() {
    let errors = vec![
        "App.mxml: Error: alpha".to_string(),
        "App.mxml: Error: beta".to_string(),
        "App.mxml: Error: gamma".to_string(),
    ];
    let rendered = render_post_diagnostic_blocks(&errors);
    for error in &errors {
        assert!(rendered.contains(error.as_str()), "missing body: {error}");
    }
    assert_eq!(rendered.matches(": Error:").count(), errors.len());
    assert!(rendered.ends_with("\n\n"));
}

use flex_compiler_core::{
    AscAdapter, CompileConfig, Driver, GeneratedKind, NoPreLink, NullBenchmark, Source,
    SubCompiler, SymbolTable,
};
use mxmlc_cli::cli::drive_post::is_prelink_generated_loader_unit;

/// Compile one generated source through the driver and return its
/// exemption verdict (kind propagates Source → CompilationUnit).
fn exempt(name: &str, kind: GeneratedKind) -> bool {
    let asc = AscAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let source = Source::generated_with_kind(
        name,
        "package { public class _Main_mx_managers_SystemManager {} }",
        kind,
    );
    let link = driver
        .compile(vec![source], &mut symbols, &mut pre)
        .expect("unit compile");
    is_prelink_generated_loader_unit(&link.units[0])
}

#[test]
fn exemption_keys_on_kind_not_name() {
    // Innocuous names, exempt kinds (fail-before: name rules
    // would have kept these in the version check).
    for kind in [
        GeneratedKind::FlexInit,
        GeneratedKind::SystemManagerLoader,
        GeneratedKind::ModuleFactoryLoader,
        GeneratedKind::WatcherSetup,
        GeneratedKind::BundleInfo,
    ] {
        assert!(exempt("zzz.as", kind), "{kind:?} must be exempt");
    }
    // Decisive names, non-exempt kinds (fail-before inverted):
    // the Styles unit IS version-checked in the reference.
    assert!(!exempt("_App_Styles.as", GeneratedKind::Styles));
    assert!(!exempt(
        "_App_FlexInit-generated.as",
        GeneratedKind::EmbedAsset
    ));
    assert!(!exempt(
        "_mx_managers_SystemManager.as",
        GeneratedKind::OtherGenerated
    ));
    assert!(!exempt(
        "_CompiledResourceBundleInfo-generated.as",
        GeneratedKind::None
    ));
}
