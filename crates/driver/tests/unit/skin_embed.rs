//! `[Embed(skinClass)]` link dependency (Java `EmbedSkinClassEvaluator`).

use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{Driver, NullBenchmark, SwcAdapter};
use flex_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};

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
    // The drained skin subclass (: driver-side
    // `addGeneratedSources`) compiles in the same batch, so the
    // skin class and the interfaces the generated subclass
    // implements must resolve — presence stubs like the hermetic
    // generated-unit fixtures (`framework.swc` locations).
    for qname in [
        "mx.core.IBorder",
        "mx.core.IFlexAsset",
        "mx.core.IFlexDisplayObject",
        "mx.core.EdgeMetrics",
        "mx.utils.NameUtil",
        "flash.display.Sprite",
    ] {
        symbols.define_str(qname, "framework.swc");
    }
    // Real stub sources for the members the generated subclass
    // accesses (`generated_units.rs` stub shape).
    let dir = std::env::temp_dir().join(format!("flex-skin-stubs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("stub dir");
    let rectangle = dir.join("Rectangle.as");
    std::fs::write(
        &rectangle,
        "package flash.geom { public class Rectangle { public var left:Number; \
         public var top:Number; public var right:Number; public var bottom:Number; } }",
    )
    .expect("rectangle stub");
    symbols.define_str("flash.geom.Rectangle", &rectangle.to_string_lossy());
    let plain_skin = dir.join("PlainSkin.as");
    std::fs::write(
        &plain_skin,
        "package skins { import flash.geom.Rectangle; public class PlainSkin { \
         public var name:String; public var width:Number; public var height:Number; \
         public var x:Number; public var y:Number; public var scale9Grid:Rectangle; } }",
    )
    .expect("plain skin stub");
    symbols.define_str("skins.PlainSkin", &plain_skin.to_string_lossy());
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
        unit.deps
            .list
            .iter()
            .any(|dep| dep.name == flex_ids::QName::parse_any("skins.PlainSkin")),
        "{:?}",
        unit.deps.list.clone()
    );
}
