//! `[Embed(skinClass)]` link dependency (Java `EmbedSkinClassEvaluator`).

use flex_compiler_core::{
    AscAdapter, CompileConfig, CssAdapter, Driver, MxmlAdapter, NoPreLink, NullBenchmark, Source,
    SubCompiler, SwcAdapter, SymbolTable, mime,
};

const SKIN_CLASS_EMBED_AS3: &str = r#"package {
  import flash.display.Sprite;
  public class Main extends Sprite {
    [Embed(skinClass="skins.PlainSkin")]
    public var S:Class;
    public function Main() { super(); }
  }
}"#;

#[test]
fn skin_class_embed_records_skin_dependency() {
    // A `skinClass` embed stages no asset, so the skin class must be added
    // to the unit's deps to be pulled into the link.
    let (asc, mxml, css, swc) = (
        AscAdapter::new(),
        MxmlAdapter::new(),
        CssAdapter::new(),
        SwcAdapter::new(),
    );
    let config = CompileConfig {
        conservative: true,
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        config,
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline("Main.as", mime::AS, SKIN_CLASS_EMBED_AS3)];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    let unit = link
        .units
        .iter()
        .find(|u| u.source_name == "Main.as")
        .expect("unit");
    assert!(
        unit.dependencies.iter().any(|dep| dep == "skins.PlainSkin"),
        "{:?}",
        unit.dependencies
    );
}
