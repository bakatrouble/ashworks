//! Root-class source branches of `CompcPreLink.codegenRootClass`
//! (`CompcPreLink.java:360-405`) on synthetic input: the font-less RSL
//! Sprite root and the fonts-present `PreLink.codegenModuleFactory`
//! body (`PreLink.java:1834-1933`).

use flex_compiler::compc::library::root_source;

const ROOT: &str = "_cafef00d_mx_core_FlexModuleFactory";

/// The empty font list takes `codegenRSLRootClass`
/// (`CompcPreLink.java:367-371,445-472`): a Sprite root with only
/// the RSL security wrappers, no factory interfaces or font block.
#[test]
fn empty_font_list_keeps_the_rsl_sprite_root() {
    let code = root_source(ROOT, &[]);
    assert!(asc_frontend::parser::parse(&code).is_ok(), "{code}");
    assert!(
        code.contains("    extends flash.display.Sprite\n"),
        "{code}"
    );
    assert!(!code.contains("IFlexModuleFactory"), "{code}");
    assert!(!code.contains("registerFonts"), "{code}");
    assert!(
        code.contains("public function allowDomainInRSL(... domains):void"),
        "{code}"
    );
}

fn factory_with_fonts() -> String {
    root_source(
        ROOT,
        &[
            ("MyFace".to_string(), true, false),
            ("MyFace".to_string(), false, true),
        ],
    )
}

/// A non-empty font list takes the factory branch
/// (`CompcPreLink.java:376-393`) and ports the full
/// `codegenModuleFactory` body for `isLibraryCompile=true`:
/// class shape and imports (`PreLink.java:1863-1867,2035-2098,2140-2151`).
#[test]
fn font_list_ports_the_library_factory_shape() {
    let code = factory_with_fonts();
    assert!(asc_frontend::parser::parse(&code).is_ok(), "{code}");
    // Class shape: PreLink.java:1863-1867.
    assert!(code.contains("[ExcludeClass]\n"), "{code}");
    // FLEX-231 genco emit: class declaration on one line (was wrapped
    // by the hand-built string emitter). Formatting-only; same decl.
    assert!(
        code.contains("extends flash.display.Sprite implements IFlexModuleFactory, ISWFContext"),
        "{code}"
    );
    assert!(!code.contains("override"), "{code}");
    // Imports: codegenImports / codegenEventImport (PreLink.java:2035-2098,2140-2151).
    // FLEX-231 genco emit: no blank line after `package {`. Formatting-only.
    assert!(
        code.starts_with(
            "package\n{\nimport flash.events.Event\nimport flash.display.LoaderInfo;\n"
        ),
        "{code}"
    );
    assert!(
        code.contains("import mx.core.EmbeddedFontRegistry;\n"),
        "{code}"
    );
    assert!(
        code.contains("import mx.preloaders.SparkDownloadProgressBar;\n"),
        "{code}"
    );
}

/// The body of the factory (`PreLink.java:1872-1929`): constructor,
/// library stubs, `create()` font registration, `info()` and the
/// security wrappers.
#[test]
fn font_list_ports_the_library_factory_body() {
    let code = factory_with_fonts();
    // Constructor + font-complete listener: PreLink.java:1872-1874,2293-2305,2316-2332.
    assert!(code.contains("        super();\n"), "{code}");
    assert!(
        code.contains(
            "this.root.loaderInfo.addEventListener(Event.COMPLETE, RSLRootCompleteListener);"
        ),
        "{code}"
    );
    // Library stubs: PreLink.java:2561-2619,2458-2517.
    assert!(code.contains("public function addPreloadedRSL("), "{code}");
    assert!(
        code.contains("public function getImplementation("),
        "{code}"
    );
    assert!(
        code.contains("public function registerImplementation("),
        "{code}"
    );
    assert!(
        code.contains("public function get allowDomainsInNewRSLs():Boolean"),
        "{code}"
    );
    // create() registers fonts: PreLink.java:1891-1905,1970-1986,2003-2015.
    assert!(
        code.contains("        var mainClassName:String = String(params[0])\n"),
        "{code}"
    );
    assert!(
        code.contains("EmbeddedFontRegistry.registerFonts(info()[\"fonts\"], this);"),
        "{code}"
    );
    // info() carries only currentDomain + fonts: PreLink.java:2179,2265-2266,1572-1627.
    assert!(
        code.contains("currentDomain: ApplicationDomain.currentDomain"),
        "{code}"
    );
    // Faces of one family union their flags into a single entry
    // (codegenFontList, PreLink.java:1587-1602).
    // FLEX-231 genco ObjectItem emit: spaced colons (genco-as3 default).
    // Formatting-only; same keys/values/order (semantic equivalence
    // verified per case, standing policy 2026-12-18).
    assert!(
        code.contains("\"MyFace\": {regular: false, bold: true, italic: true, boldItalic: false}"),
        "{code}"
    );
    assert!(!code.contains("mainClassName: \""), "{code}");
    assert!(!code.contains("compiledLocales"), "{code}");
    // Security wrappers: PreLink.java:2525-2550.
    assert!(code.contains("public function allowDomainInRSL("), "{code}");
}

/// General import rules of `codegenImports` that the CompcPreLink
/// call leaves at their Java defaults, exercised here with the
/// non-default arms (`PreLink.java:1810-1825,2065-2070,2074-2079`).
#[test]
fn factory_import_rules_follow_configuration() {
    let font = [("MyFace".to_string(), false, false)];
    let bare =
        flex_compiler_core::codegen::emit_library_root_factory(ROOT, &font, None, None, true);
    assert!(!bare.contains("FlexVersion"), "{bare}");
    assert!(!bare.contains("mx.styles.StyleManager"), "{bare}");

    let configured = flex_compiler_core::codegen::emit_library_root_factory(
        ROOT,
        &font,
        Some("mx.preloaders.SparkDownloadProgressBar"),
        Some("4.16.0"),
        false,
    );
    assert!(
        configured.contains("import mx.core.FlexVersion;\n"),
        "{configured}"
    );
    assert!(
        configured.contains("FlexVersion.compatibilityVersionString = \"4.16.0\";"),
        "{configured}"
    );
    assert!(
        configured.contains("import mx.styles.StyleManager;\n"),
        "{configured}"
    );
    assert!(
        configured.contains("import mx.core.mx_internal;\n"),
        "{configured}"
    );
}
