//! `checkResourceBundles` driver resolution tests (public API only).

use flex_driver::{Driver, NullBenchmark};
use flex_resolve::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, NoPreLink, Source, SubCompiler,
    SymbolTable, mime,
};

/// Sub-compiler that records bundle history/definitions at parse1 the
/// way the MXML and I18n adapters do: the consumer names a bundle in
/// `resourceBundleHistory`; the `.properties` unit defines the
/// compiled bundle class and names its own bundle.
struct BundleFakeCompiler;

impl SubCompiler for BundleFakeCompiler {
    fn name(&self) -> &'static str {
        "bundle-fake"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        matches!(mime, mime::AS | mime::PROPERTIES)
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
        if unit.source_name.ends_with(".properties") {
            unit.defs
                .add_top_level(flex_ids::QName::parse_any("en_US$MyBundle_properties"));
            unit.assets
                .add_resource_bundle(flex_ids::QName::from_parts("", "MyBundle"));
        } else {
            unit.defs.add_top_level(flex_ids::QName::parse_any("Main"));
            unit.assets
                .add_resource_bundle(flex_ids::QName::from_parts("", "MyBundle"));
            unit.assets
                .add_resource_bundle(flex_ids::QName::from_parts("", "Missing"));
        }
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
        unit.generated.set_bytes(vec![0xAB, 0xCD]);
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

/// `checkResourceBundles` resolution (`CompilerAPI.java:4370-4393`):
/// the consumer's `resource_bundles` carry the bundle unit's
/// top-level definitions; an unprovided bundle name resolves to
/// nothing, and the bundle unit itself carries no self edge.
#[test]
fn check_resource_bundles_resolves_history_to_bundle_defs() {
    let fake = BundleFakeCompiler;
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(CompileConfig::default(), vec![&fake], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![
        Source::root("Main.as", mime::AS),
        Source::new(
            "locale/en_US/MyBundle.properties",
            mime::PROPERTIES,
            "test",
            2,
        ),
    ];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    let main = link
        .units
        .iter()
        .find(|u| u.source_name == "Main.as")
        .expect("main unit");
    assert_eq!(
        main.assets
            .resource_bundles
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>(),
        vec!["en_US$MyBundle_properties"]
    );
    let bundle = link
        .units
        .iter()
        .find(|u| u.source_name.ends_with("MyBundle.properties"))
        .expect("bundle unit");
    assert!(bundle.assets.resource_bundles.is_empty(), "{bundle:?}");
}
