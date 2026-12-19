//! FXG adapter tests: `FXGCompiler` parity (public API only).
//!
//! Covers validation-shaped aborts (exact `FXG parse exception` bodies),
//! drift warnings, component QName registration, the StyleModule framework
//! dependencies that re-land the CSS cursor-block closure, and `.fxg`
//! source-path discovery.

use flex_compiler_core::{
    CompileConfig, CompileError, CompilerSlot, CssAdapter, Driver, FxgAdapter, NoPreLink,
    NullBenchmark, Source, SubCompiler, SymbolTable, mime,
};

const BAD_ATTR: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect bogusAttr=\"1\"/></Graphic>";
const BAD_ELEM: &str =
    "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Blorp/><Rect/></Graphic>";
const BAD_XML: &str = "<Graphic><Rect></Graphic>";
const BAD_VER: &str =
    "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"9.9\"><Rect/></Graphic>";
const GOOD_X0: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><Rect x=\"10\" y=\"10\" width=\"50\" height=\"50\"><fill><SolidColor color=\"#FF0000\" alpha=\"0.8\"/></fill></Rect></Graphic>";
const RICH_TEXT_X9: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><RichText color=\"#112233\" fontSize=\"14\"><content><p><span>Rich </span></p></content></RichText></Graphic>";

fn drive_fxg(name: &str, text: &str) -> Result<flex_compiler_core::LinkInput, CompileError> {
    let fxg = FxgAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&fxg as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    driver.compile(
        vec![Source::inline(name, mime::FXG, text)],
        &mut symbols,
        &mut pre,
    )
}

#[test]
fn fxg_adapter_slot_and_mime() {
    let fxg = FxgAdapter::new();
    assert_eq!(fxg.slot(), CompilerSlot::Fxg);
    assert_eq!(CompilerSlot::Fxg.mime(), mime::FXG);
    assert!(fxg.is_supported(mime::FXG));
    assert!(!fxg.is_supported(mime::MXML));
}

#[test]
fn fxg_adapter_reports_parse_exception_body() {
    let error = drive_fxg("fxg/views/bad3.fxg", BAD_ATTR).expect_err("bad attr aborts");
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 1, "{body}");
    let caret = format!("{}^", " ".repeat(81));
    assert_eq!(
        body,
        format!(
            "fxg/views/bad3.fxg(1): col: 82: Error: FXG parse exception: Attribute 'bogusAttr' not supported by node 'Rect'.\n\n{BAD_ATTR}\n{caret}\n"
        ),
        "{body}"
    );
}

#[test]
fn fxg_adapter_reports_unknown_element_body() {
    let error = drive_fxg("fxg/views/bad2.fxg", BAD_ELEM).expect_err("bad elem aborts");
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("(1): col: 69: Error: FXG parse exception: Element name 'Blorp' is unknown in FXG Version '2.0'."),
        "{body}"
    );
}

#[test]
fn fxg_adapter_rejects_non_fxg_root() {
    let error = drive_fxg("fxg/views/bad.fxg", BAD_XML).expect_err("bad root aborts");
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("(1): col: 10: Error: FXG parse exception: <Graphic> must be the root node of an FXG document."),
        "{body}"
    );
}

#[test]
fn fxg_adapter_warns_on_major_version_drift() {
    let input = drive_fxg("fxg/views/bad4.fxg", BAD_VER).expect("drift warns");
    assert_eq!(input.units.len(), 1);
    let diags = &input.units[0].diags.list;
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert!(
        diags[0].text.contains("(1): col: 61 Warning: Major version of this FXG file is greater than major version supported by this compiler."),
        "{diags:?}"
    );
}

#[test]
fn fxg_adapter_defines_component_qname_and_skeleton() {
    let input = drive_fxg("fxg/views/x0.fxg", GOOD_X0).expect("valid fxg compiles");
    assert_eq!(input.units.len(), 1);
    let unit = &input.units[0];
    assert!(
        unit.defs
            .definitions()
            .any(|def| def == flex_ids::QName::parse_any("fxg.views.x0")),
        "{:?}",
        unit.defs.definitions().collect::<Vec<_>>()
    );
    assert!(
        unit.deps.list.iter().any(|dep| dep
            .name
            .dotted()
            .to_string()
            .contains("SpriteVisualElement")),
        "{:?}",
        unit.deps.list.clone()
    );
    assert!(unit.generated.bytes().is_some(), "skeleton ABC emitted");
    // The reference skeleton assigns the Graphic viewport in the ctor
    // (`GraphicClassGenerator`), Java-double formatted.
    let generated = unit.generated.text().unwrap_or("");
    assert!(
        generated.contains("viewWidth = 100.0;"),
        "viewWidth assignment missing: {generated}"
    );
    assert!(
        generated.contains("viewHeight = 100.0;"),
        "viewHeight assignment missing: {generated}"
    );
}

#[test]
fn fxg_adapter_emits_text_wrapper_units() {
    let input = drive_fxg("fxg/views/x9.fxg", RICH_TEXT_X9).expect("rich text fxg compiles");
    let unit = &input.units[0];
    assert_eq!(
        unit.assets.embed_classes.len(),
        1,
        "{:?}",
        unit.assets.embed_classes
    );
    let embed_class = &unit.assets.embed_classes[0];
    let (qname, source) = (&embed_class.qname, &embed_class.code);
    assert!(
        qname.to_string().starts_with("fxg.views.x9_Text"),
        "wrapper qname: {qname}"
    );
    assert!(source.contains("createText()"), "wrapper source: {source}");
    assert!(
        unit.deps.contains_name(qname),
        "skeleton must depend on the wrapper: {:?}",
        unit.deps.list.clone()
    );
    // The wrapper's imports seed the SWC `[ResourceBundle]` metadata
    // harvest (PreLink.java:848-857): `spark.components.RichText` reaches
    // `spark.utils.TextUtil`, whose metadata carries the bundle name. Only
    // assert the derived roots here — the name itself comes from the SWC.
    let roots = flex_compiler_core::codegen::scrape_as3_imports(source);
    assert!(
        roots.iter().any(|name| name == "spark.components.RichText"),
        "wrapper imports must seed the metadata harvest: {roots:?}"
    );
    // No-text views emit no wrapper units and no roots.
    let plain = drive_fxg("fxg/views/x0.fxg", GOOD_X0).expect("plain fxg compiles");
    assert!(plain.units[0].assets.embed_classes.is_empty());
    assert!(
        plain.units[0]
            .assets
            .embed_classes
            .iter()
            .flat_map(|c| flex_compiler_core::codegen::scrape_as3_imports(&c.code))
            .next()
            .is_none()
    );
}

/// Import roots are scraped verbatim; wildcards name no single SWC
/// definition, so they cannot seed the `[ResourceBundle]` metadata harvest.
#[test]
fn fxg_wrapper_import_roots_skip_wildcards() {
    let source = "import flash.events.Event;\nimport flashx.textLayout.elements.*;\nimport mx.core.mx_internal;\nimport spark.components.RichText;\n";
    assert_eq!(
        flex_compiler_core::codegen::scrape_as3_imports(source),
        vec![
            "flash.events.Event".to_string(),
            "mx.core.mx_internal".to_string(),
            "spark.components.RichText".to_string(),
        ]
    );
}

/// The CSS cursor-block regression: without the StyleModule framework
/// references the closure walk links nothing and the factory SWF loses
/// its cursor art (e2e-status blocker 2). The adapter must record them.
#[test]
fn css_adapter_generate_records_style_module_deps() {
    let css = CssAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&css as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let input = driver
        .compile(
            vec![Source::inline(
                "Main.css",
                mime::CSS,
                "@namespace s \"library://ns.adobe.com/flex/spark\";\ns|Button { color: red; }",
            )],
            &mut symbols,
            &mut pre,
        )
        .expect("css compiles");
    assert_eq!(input.units.len(), 1);
    let deps: Vec<String> = input.units[0].deps.names().map(|q| q.to_string()).collect();
    let deps = &deps;
    for want in [
        "mx.modules.ModuleBase",
        "mx.styles.IStyleModule",
        "mx.styles.CSSStyleDeclaration",
        "mx.styles.StyleManager",
        "mx.styles.IStyleManager2",
        "mx.styles.CSSCondition",
        "mx.styles.CSSSelector",
    ] {
        assert!(deps.contains(&want.to_string()), "{want} in {deps:?}");
    }
}

#[test]
fn source_path_discovers_fxg_views() {
    let dir = std::env::temp_dir().join(format!(
        "flex-fxg-resolve-{}-{}",
        std::process::id(),
        "views"
    ));
    std::fs::create_dir_all(dir.join("fxg/views")).expect("temp dir");
    std::fs::write(dir.join("fxg/views/x0.fxg"), GOOD_X0).expect("temp fxg");
    let path = flex_compiler_core::SourcePath::from_directories(
        vec![dir.to_string_lossy().into_owned()],
        false,
    );
    let found = path.find_file("fxg.views.x0").expect("no duplicate");
    assert_eq!(found, Some(dir.join("fxg/views/x0.fxg")));
    let source = path.resolve_source("fxg.views.x0").expect("resolves");
    assert_eq!(source.mime, mime::FXG);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn fxg_warning_path_drops_dot_segments() {
    // Source-path joins carry `.` segments (`dir/./fxg/views/x.fxg`); the
    // printed location must be the normalized path the reference prints.
    let dir = std::env::temp_dir().join(format!("flex-fxg-dot-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("fxg/views")).expect("temp dir");
    let file = dir.join("fxg/views/bad4.fxg");
    std::fs::write(&file, BAD_VER).expect("temp fxg");
    let dotted = dir.join(".").join("fxg/views/bad4.fxg");
    let fxg = FxgAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&fxg as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let input = driver
        .compile(
            vec![Source::file(dotted, mime::FXG)],
            &mut symbols,
            &mut pre,
        )
        .expect("drift warns");
    let diags = &input.units[0].diags.list;
    let expected = format!("{}(1): col: 61 Warning", file.display());
    assert!(diags[0].text.starts_with(&expected), "{diags:?}");
    assert!(!diags[0].text.contains("/./"), "{diags:?}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn fxg_unit_registers_its_view_as_a_movie_asset() {
    // The unit registers its view under the component class for the
    // linker: qualified class name, FXG mime, and the FXG source
    // bytes the linker transcodes. Byte-identical carriage of the
    // authored source is retained — lossy carriage would change
    // what the linker sees.
    let input = drive_fxg("fxg/views/x0.fxg", GOOD_X0).expect("view compiles");
    let assets = &input.units[0].assets.assets;
    assert_eq!(assets.len(), 1, "{assets:?}");
    let asset = assets
        .iter()
        .find(|a| a.class_name == flex_ids::QName::parse_any("fxg.views.x0"))
        .expect("view asset registered by class name");
    assert_eq!(asset.mime, mime::FXG);
    assert_eq!(asset.bytes, GOOD_X0.as_bytes());
    let text = std::str::from_utf8(&asset.bytes).expect("asset bytes are the FXG text");
    assert!(text.contains("SolidColor"), "{text}");
    // Negative: a different view registers different bytes under its
    // own class name (registration is per-view, not a shared stub).
    let other = drive_fxg("fxg/views/x9.fxg", RICH_TEXT_X9).expect("other view compiles");
    let other_asset = &other.units[0].assets.assets[0];
    assert_eq!(
        other_asset.class_name,
        flex_ids::QName::parse_any("fxg.views.x9")
    );
    assert_ne!(other_asset.bytes, asset.bytes);
}

#[test]
fn fxg_bitmap_image_is_read_beside_the_view() {
    // `cm-v-fxg-10`: `@Embed('a.png')` names a file next to the view; the
    // adapter carries its bytes on the unit so the linker can decode it.
    const BITMAP_VIEW: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect x=\"10\" y=\"10\" width=\"30\" height=\"30\"><fill><BitmapFill source=\"@Embed('a.png')\"/></fill></Rect></Graphic>";
    let dir = std::env::temp_dir().join(format!("flex-fxg-image-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("fxg/views")).expect("temp dir");
    std::fs::write(dir.join("fxg/views/a.png"), b"PNG-BYTES").expect("temp png");
    let view = dir.join("fxg/views/x10.fxg");
    std::fs::write(&view, BITMAP_VIEW).expect("temp fxg");
    let fxg = FxgAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&fxg as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let input = driver
        .compile(vec![Source::file(&view, mime::FXG)], &mut symbols, &mut pre)
        .expect("view compiles");
    let assets = &input.units[0].assets.assets;
    assert_eq!(assets[0].images.len(), 1, "{assets:?}");
    assert_eq!(assets[0].images[0].source, std::path::Path::new("a.png"));
    assert_eq!(assets[0].images[0].bytes, b"PNG-BYTES");
    std::fs::remove_dir_all(&dir).ok();
}
