//! Snapshot tests for the CSS codegen emitters (`flex_css::gen`).
//!
//! Each test parses a real SDK stylesheet (or a small synthetic `@font-face`
//! fixture), runs one emitter in both Flex 4 (`advanced`) and Flex 3
//! (`legacy`) modes where applicable, and diffs the output byte-for-byte
//! against `tests/snapshots/*.expected.as`. Regenerate snapshots only by
//! reviewing `cargo run -p flex-css --example dump_gen` output into
//! `/tmp/opencode/cssgen` and copying the reviewed files over.

use flex_css::r#gen::{
    CodegenOptions, emit_font_face_rules, emit_style_def_class, emit_style_library,
    emit_style_module,
};
use flex_css::parse_stylesheet;

const BASIC_TESTS: &str =
    include_str!("../../../apache-flex-sdk-4.16.1-src/frameworks/tests/basicTests/BasicTests.css");
const SPARK_DEFAULTS: &str =
    include_str!("../../../apache-flex-sdk-4.16.1-src/frameworks/projects/spark/defaults.css");
const MX_DEFAULTS: &str =
    include_str!("../../../apache-flex-sdk-4.16.1-src/frameworks/projects/mx/defaults.css");
const SPARK_COBALT: &str = include_str!(
    "../../../apache-flex-sdk-4.16.1-src/samples/themes/spark_cobalt/spark_cobalt.css"
);

const FONT_FIXTURE: &str = "@font-face {\n\
     src: local(\"T-26 Typeka Mix\"), url(\"fonts/magda-extra\");\n\
     fontFamily: TestFont;\n\
     fontWeight: bold;\n\
     fontStyle: italic;\n\
     embedAsCFF: true;\n\
     unicode-range: \"U+0-7F\";\n\
     }\n\
     Button { fontFamily: TestFont; color: red; }";

fn opts(advanced: bool) -> CodegenOptions {
    CodegenOptions {
        advanced,
        allow_duplicate_default_style_declarations: false,
        module_name: "GeneratedStyleModule".to_string(),
    }
}

fn check(name: &str, actual: &str) {
    let expected = std::fs::read_to_string(format!(
        "{}/tests/snapshots/{name}",
        manifest_dir().display()
    ))
    .unwrap_or_else(|_| panic!("missing snapshot {name}"));
    assert_eq!(actual, expected, "snapshot mismatch for {name}");
}

#[test]
fn spark_defaults_advanced_module() {
    let sheet = parse_stylesheet(SPARK_DEFAULTS);
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let out = emit_style_module(&sheet, &opts(true), None);
    assert!(!out.mappings.is_empty(), "setLocalStyle lines must map");
    assert!(
        out.mappings.iter().all(|mapping| mapping.css_line > 0),
        "mappings need source lines"
    );
    // Spot-check the structure the snapshot pins in full.
    assert!(
        out.code.contains(
            "public class GeneratedStyleModule extends ModuleBase implements IStyleModule"
        )
    );
    assert!(
        out.code
            .contains("condition = new CSSCondition(\"class\", \"emphasized\");")
    );
    assert!(
        out.code
            .contains("\"skinClass\", spark.skins.spark.ButtonSkin)")
    );
    assert!(
        out.code
            .contains("[Embed(source=\"Assets.swf\", symbol=\"cursorStretch\")]")
    );
    assert!(
        out.code
            .contains("private function unloadStyleDeclarations():void")
    );
    check("spark-defaults.adv.module.expected.as", &out.code);
}

#[test]
fn mx_defaults_advanced_module() {
    let sheet = parse_stylesheet(MX_DEFAULTS);
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let out = emit_style_module(&sheet, &opts(true), None);
    assert!(out.code.contains("import mx.skins.spark.BorderSkin;"));
    assert!(
        out.code
            .contains("[Embed(source=\"assets/CalendarIcon.png\")]")
    );
    check("mx-defaults.adv.module.expected.as", &out.code);
}

#[test]
fn cobalt_theme_modules_both_paths() {
    let sheet = parse_stylesheet(SPARK_COBALT);
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let advanced = emit_style_module(&sheet, &opts(true), None);
    assert!(advanced.code.contains("selectorString = \"global\";"));
    assert!(
        advanced
            .code
            .contains("style.mx_internal::setLocalStyle(\"chromeColor\", 0x294867);")
    );
    assert!(!advanced.code.contains("if (styleManager.acceptMediaList"));
    check("cobalt.adv.module.expected.as", &advanced.code);

    let legacy = emit_style_module(&sheet, &opts(false), None);
    assert!(!legacy.code.contains("CSSCondition"));
    assert!(legacy.code.contains("unloadGlobal = true;"));
    check("cobalt.leg.module.expected.as", &legacy.code);
}

#[test]
fn cobalt_style_def_class() {
    let sheet = parse_stylesheet(SPARK_COBALT);
    let out = emit_style_def_class("GeneratedStyleDef", &sheet, &opts(true));
    assert!(out.mappings.is_empty(), "StyleDef.vm has no embedText");
    assert!(out.code.contains(
        "ObjectUtil.compare(new style.defaultFactory(), new mergedStyle.defaultFactory())"
    ));
    check("cobalt.adv.styledef.expected.as", &out.code);
}

#[test]
fn spark_library_and_basic_tests_media() {
    let spark = parse_stylesheet(SPARK_DEFAULTS);
    let library = emit_style_library(&spark, &opts(true));
    assert!(library.code.contains("public class GeneratedStyleModule"));
    check("spark-defaults.library.expected.as", &library.code);

    let basic = parse_stylesheet(BASIC_TESTS);
    assert!(basic.warnings.is_empty(), "{:?}", basic.warnings);
    let advanced = emit_style_module(&basic, &opts(true), None);
    assert!(advanced.code.contains(
        "if (styleManager.acceptMediaList(\"(os-platform:\\\"Android\\\") and (application-dpi:160)\")"
    ));
    check("basic-tests.adv.module.expected.as", &advanced.code);

    // Flex 3 ignores @media rules entirely.
    let legacy = emit_style_module(&basic, &opts(false), None);
    assert!(!legacy.code.contains("acceptMediaList"));
    check("basic-tests.leg.module.expected.as", &legacy.code);
}

#[test]
fn font_face_rules_snapshot() {
    let sheet = parse_stylesheet(FONT_FIXTURE);
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let out = emit_font_face_rules(&sheet);
    assert!(out.code.contains("public class _FontFaceRules"));
    assert!(out.code.contains("_embed__font_TestFont_bold_italic"));
    check("fontface-rules.expected.as", &out.code);

    // The same sheet's module carries the font embed plus Font.registerFont.
    let module = emit_style_module(&sheet, &opts(true), None);
    assert!(
        module
            .code
            .contains("Font.registerFont(_embed__font_TestFont_bold_italic);")
    );
}

/// Package dir at run time (`CARGO_MANIFEST_DIR` is set by cargo
/// test/nextest for the test binary; never bake it at compile time,
/// so reflink-copied target dirs reuse binaries without stale
/// checkout paths). Fallback for direct binary execution: nearest
/// cwd ancestor holding a `Cargo.toml`.
fn manifest_dir() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        return std::path::PathBuf::from(dir);
    }
    let mut dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    loop {
        if dir.join("Cargo.toml").is_file() {
            return dir;
        }
        assert!(
            dir.pop(),
            "CARGO_MANIFEST_DIR unset and no Cargo.toml above cwd; run via cargo test/nextest"
        );
    }
}
