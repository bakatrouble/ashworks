//! Inline `<fx:Component>` binding scope tests (split from
//! `builder_checks` for the 400-line layout cap).

#![expect(clippy::unwrap_used, reason = "integration test: fail loudly on bugs")]

use flex_as3::adapters::MxmlAdapter;
use flex_driver::{Driver, NullBenchmark};
use flex_resolve::{
    CompileConfig, CompileError, NoPreLink, Source, SubCompiler, SymbolTable, mime,
};

const HEAD: &str = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
    xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:mx=\"library://ns.adobe.com/flex/mx\">";

/// Compile one inline MXML document through the MXML adapter only and
/// return `(errors, body)` from the rendered diagnostics.
fn compile_mxml(body: &str) -> (usize, String) {
    let mxml = MxmlAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&mxml as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let source = format!("{HEAD}{body}</s:Application>");
    let roots = vec![Source::inline("Main.mxml", mime::MXML, source)];
    let err = driver.compile(roots, &mut symbols, &mut pre).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = err else {
        panic!("expected pre-rendered diagnostics, got {err:?}");
    };
    (errors, body)
}

#[test]
fn inline_component_bindings_do_not_see_host_members() {
    use flex_as3::adapters::{AscAdapter, CssAdapter};
    use flex_driver::SwcAdapter;
    // Forward-reference binding probe: an inline
    // `<fx:Component>` is a separate unit
    // (`InterfaceCompiler.createInlineComponentUnit`,
    // `InterfaceCompiler.java:1418-1473`), so its bindings resolve
    // against the inline document only — unqualified host `id`s and
    // script vars are undefined there in either declaration order,
    // while explicit `outerDocument.…` (`DocumentInfo.java:80-84`)
    // and inline-local ids resolve.
    let renderer = |expr: &str| {
        format!(
            "<s:List id=\"lst\"><s:itemRenderer><fx:Component>\
             <s:ItemRenderer><s:Label text=\"{{{expr}}}\"/></s:ItemRenderer>\
             </fx:Component></s:itemRenderer></s:List>"
        )
    };
    let (errors, body) = compile_mxml(&format!(
        "<s:TextInput id=\"outerLater\" text=\"hi\"/>{}",
        renderer("outerLater.text")
    ));
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Access of undefined property outerLater."),
        "{body}"
    );
    let (errors, body) = compile_mxml(&format!(
        "<fx:Script><![CDATA[[Bindable] public var scriptVar:String = \"x\";]]></fx:Script>{}",
        renderer("scriptVar")
    ));
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Access of undefined property scriptVar."),
        "{body}"
    );

    let compile_ok = |source: &str| {
        let (asc, mxml, css, swc) = (
            AscAdapter::new(),
            MxmlAdapter::new(),
            CssAdapter::new(),
            SwcAdapter::new(),
        );
        let mut bench = NullBenchmark;
        let mut driver = Driver::new(
            CompileConfig::default(),
            vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
            &mut bench,
        );
        let mut symbols = SymbolTable::default();
        let mut pre = NoPreLink;
        let roots = vec![Source::inline("Main.mxml", mime::MXML, source.to_string())];
        driver
            .compile(roots, &mut symbols, &mut pre)
            .expect("inline binding in scope must compile");
    };
    compile_ok(&format!(
        "{HEAD}<s:TextInput id=\"outerLater\" text=\"hi\"/>{}</s:Application>",
        renderer("outerDocument.outerLater.text")
    ));
    compile_ok(&format!(
        "{HEAD}<s:List id=\"lst\"><s:itemRenderer><fx:Component>\
         <s:ItemRenderer><s:TextInput id=\"innerInput\"/>\
         <s:Label text=\"{{innerInput.text}}\"/></s:ItemRenderer>\
         </fx:Component></s:itemRenderer></s:List></s:Application>"
    ));
}

fn compile_doc(source: &str) -> Result<(), CompileError> {
    use flex_as3::adapters::{AscAdapter, CssAdapter};
    use flex_driver::SwcAdapter;
    let (asc, mxml, css, swc) = (
        AscAdapter::new(),
        MxmlAdapter::new(),
        CssAdapter::new(),
        SwcAdapter::new(),
    );
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline("T.mxml", mime::MXML, source.to_string())];
    driver.compile(roots, &mut symbols, &mut pre).map(|_| ())
}

const SKIN_HEAD: &str = "<s:Skin xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
    xmlns:s=\"library://ns.adobe.com/flex/spark\">";

#[test]
fn script_close_tag_in_comment_does_not_truncate_script_region() {
    //  PanelBorderSkin: doc prose inside a Script comment
    // carries `</code>`; the bindings text scrapes must end the
    // Script region at the matching `</fx:Script>`, not the first
    // `</` — truncating there leaked the remaining script braces
    // into the binding scan as a bogus `{…}` binding and cascaded
    // ASC syntax errors over the following members.
    let source = format!(
        "{SKIN_HEAD}<fx:Script><![CDATA[\n\
         /* the parent's size and <code>viewMetrics</code> property */\n\
         public function get backgroundImageBounds():Rectangle\n\
         {{\n    return null;\n}}\n\
         ]]></fx:Script><s:Rect id=\"r\" width=\"10\" height=\"10\"/></s:Skin>"
    );
    compile_doc(&source).expect("script with </code> in comment must compile");
}

#[test]
fn mask_binding_script_scope_resolves() {
    //  PanelBorderSkin layer 2: with a `{…}` binding
    // present, script-member loads used to report undefined (own
    // var declared later in the script + inherited `width`) —
    // the binding scope simulation flow-checked script function
    // bodies in top-level file scope. Scope statements are now
    // declaration-only (names, no bodies/initializers), matching
    // the reference: binding expressions resolve against the
    // complete generated-class scope, and script bodies are
    // analyzed by the generated-Script pass instead.
    let source = format!(
        "{SKIN_HEAD}<fx:Script><![CDATA[\n\
         override protected function updateDisplayList(uW:Number, uH:Number):void\n\
         {{\n    if (cornerRadius != width) {{ cornerRadius = width; }}\n}}\n\
         private var cornerRadius:Number;\n\
         ]]></fx:Script>\
         <s:Group id=\"contentMask\"/><s:Group id=\"contents\" mask=\"{{contentMask}}\"/>\
         </s:Skin>"
    );
    compile_doc(&source).expect("mask binding with script scope must compile");
}

/// 1x1 transparent PNG (decodes under the `image` crate).
const PNG_1X1: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

#[test]
fn leading_slash_embed_resolves_under_source_path_root() {
    //  Embed handling: `EmbedUtil.java:60-72` resolves
    // leading-slash embed sources against the owning source's
    // path root (the SourcePath entry containing the file), then
    // the SourcePath dirs. Arcade skins embed
    // `/assets/flex_skins.swf` symbols this way. Synthetic layout:
    // <root>/assets/pic.png + <root>/skins/S.mxml with the root on
    // the adapter SourcePath.
    use flex_as3::adapters::{AscAdapter, CssAdapter};
    use flex_driver::SwcAdapter;
    use flex_resolve::SourcePath;
    let dir = std::env::temp_dir().join(format!("flex-embed-root-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets")).expect("assets dir");
    std::fs::create_dir_all(dir.join("skins")).expect("skins dir");
    std::fs::write(dir.join("assets/pic.png"), PNG_1X1).expect("png");
    let main = dir.join("skins/S.mxml");
    std::fs::write(
        &main,
        "<s:Skin xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\n\
         <s:BitmapImage source=\"@Embed(source='/assets/pic.png')\"/>\n</s:Skin>",
    )
    .expect("mxml");
    let source_path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let (asc, css, swc) = (AscAdapter::new(), CssAdapter::new(), SwcAdapter::new());
    let mxml = MxmlAdapter::with_source_path(source_path);
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::file(main, mime::MXML)];
    let result = driver.compile(roots, &mut symbols, &mut pre);
    std::fs::remove_dir_all(&dir).ok();
    result.expect("leading-slash embed resolves under the source-path root");
}

#[test]
fn host_component_resolves_in_bindings_and_scripts() {
    // `[HostComponent("…")]` in `<fx:Metadata>` injects the
    // `hostComponent` var into the generated class scope at parse2
    // (`HostComponentExtension.java`; `flex-as3` host-component
    // pass), so script loads (`hostComponent.label` in a function)
    // and binding roots (`{hostComponent.label}`) resolve like
    // script-declared members. Without the metadata the same loads
    // are undefined.
    use flex_as3::adapters::{AscAdapter, CssAdapter};
    use flex_driver::SwcAdapter;
    let body = |meta: &str| {
        format!(
            "{meta}<fx:Script><![CDATA[public function go():String {{ return hostComponent.label; }}]]></fx:Script>\
             <s:Label text=\"{{hostComponent.label}}\"/>"
        )
    };
    let meta =
        "<fx:Metadata><![CDATA[[HostComponent(\"spark.components.Button\")]]]></fx:Metadata>";
    let (asc, mxml, css, swc) = (
        AscAdapter::new(),
        MxmlAdapter::new(),
        CssAdapter::new(),
        SwcAdapter::new(),
    );
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let source = format!("{HEAD}{}</s:Application>", body(meta));
    let roots = vec![Source::inline("Main.mxml", mime::MXML, source)];
    driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("hostComponent loads must compile with the metadata");
    let (errors, text) = compile_mxml(&body(""));
    assert!(errors >= 1, "{text}");
    assert!(
        text.contains("Access of undefined property hostComponent."),
        "{text}"
    );
}

/// Inline-region bindings resolve through the root element class's
/// inherited chain (`data` on a `DataRenderer` root,
/// `spark.components.DataRenderer.as:118`; `width` on a `Group`
/// root through `UIComponent`), exactly like host-document roots
/// through the document superclass (`super_scope`). Needs
/// `FLEX_HOME` for the SWC member tables (skip precedent:
/// `component_info`).
#[test]
fn inline_bindings_resolve_inherited_root_members() {
    fn seed_from(swc: &str, symbols: &mut SymbolTable) {
        use std::io::Read;
        let bytes = std::fs::read(swc).unwrap();
        let cursor = std::io::Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(cursor).unwrap();
        let mut catalog = String::new();
        archive
            .by_name("catalog.xml")
            .unwrap()
            .read_to_string(&mut catalog)
            .unwrap();
        for chunk in catalog.split("script name=\"").skip(1) {
            let end = chunk.find('"').unwrap_or(chunk.len());
            symbols.define_str(&chunk[..end].replace('/', "."), swc);
        }
    }
    let flex = std::env::var("FLEX_HOME").unwrap_or_default();
    if flex.is_empty() {
        eprintln!("SKIP inline_bindings_resolve_inherited_root_members: no FLEX_HOME");
        return;
    }
    let libs = format!("{flex}/frameworks/libs");
    let compile_seeded = |source: &str| -> Result<(), CompileError> {
        use flex_as3::adapters::{AscAdapter, CssAdapter};
        use flex_driver::SwcAdapter;
        let (asc, mxml, css, swc) = (
            AscAdapter::new(),
            MxmlAdapter::new(),
            CssAdapter::new(),
            SwcAdapter::new(),
        );
        let mut bench = NullBenchmark;
        let mut driver = Driver::new(
            CompileConfig::default(),
            vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
            &mut bench,
        );
        let mut symbols = SymbolTable::default();
        seed_from(&format!("{libs}/spark.swc"), &mut symbols);
        seed_from(&format!("{libs}/framework.swc"), &mut symbols);
        seed_from(
            &format!("{libs}/player/10.2/playerglobal.swc"),
            &mut symbols,
        );
        let mut pre = NoPreLink;
        let roots = vec![Source::inline("Main.mxml", mime::MXML, source.to_string())];
        driver.compile(roots, &mut symbols, &mut pre).map(|_| ())
    };
    let doc = |root: &str, expr: &str| {
        format!(
            "{SKIN_HEAD}<fx:Declarations><fx:Component id=\"dt\">\
             <s:{root}><s:Label text=\"{{{expr}}}\"/></s:{root}></fx:Component></fx:Declarations>\
             <s:Label text=\"hi\"/></s:Skin>"
        )
    };
    compile_seeded(&doc("DataRenderer", "data")).expect("DataRenderer data binding");
    compile_seeded(&doc("Group", "width")).expect("Group width binding");
    compile_seeded(&doc("ItemRenderer", "data")).expect("ItemRenderer data binding");
    let err = compile_seeded(&doc("Group", "data")).expect_err("Group has no data");
    let CompileError::ReportedDiagnostics { body, .. } = err else {
        panic!("expected diagnostics, got {err:?}");
    };
    assert!(
        body.contains("Access of undefined property data."),
        "{body}"
    );
}
