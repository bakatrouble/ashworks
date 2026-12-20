//! MXML `<fx:Script>` ASC diagnostics over the generated class
//! (`ImplementationCompiler.analyze*` delegate): inherited conflicts
//! (1152), undefined loads/calls with member-initializer duplication
//! and log-adapter de-duplication, literal coercions, and Lint
//! warnings, all remapped to MXML lines. The framework chain is
//! stubbed as `.as` sources (the ABC member tables read them the
//! same way as SWC traits); a dummy `.swc` seed flips the catalog
//! out of thin mode so name-resolution diagnostics surface.

use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{Driver, LinkInput, NullBenchmark, SwcAdapter};
use flex_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "flex-core-mxml-script-{name}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn write_stub(dir: &std::path::Path, rel: &str, text: &str) -> String {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(&path, text).expect("write stub");
    path.to_string_lossy().into_owned()
}

/// Symbols seeded with the stub framework chain (Application ->
/// UIComponent with public x accessor aliased under both interfaces).
fn seeded_symbols(dir: &std::path::Path) -> SymbolTable {
    let mut symbols = SymbolTable::default();
    for (qname, rel, text) in [
        (
            "mx.core.IFlexDisplayObject",
            "mx/core/IFlexDisplayObject.as",
            "package mx.core { public interface IFlexDisplayObject { function get x():Number; function set x(v:Number):void; } }",
        ),
        (
            "mx.core.IVisualElement",
            "mx/core/IVisualElement.as",
            "package mx.core { public interface IVisualElement { function get x():Number; function set x(v:Number):void; } }",
        ),
        (
            "mx.core.UIComponent",
            "mx/core/UIComponent.as",
            "package mx.core { import mx.core.IFlexDisplayObject; import mx.core.IVisualElement; public class UIComponent implements IFlexDisplayObject, IVisualElement { public function get x():Number { return 0; } public function set x(v:Number):void {} } }",
        ),
        (
            "spark.components.Application",
            "spark/components/Application.as",
            "package spark.components { import mx.core.UIComponent; public class Application extends UIComponent {} }",
        ),
        (
            "spark.components.Label",
            "spark/components/Label.as",
            "package spark.components { public class Label { public var text:String = \"\"; } }",
        ),
    ] {
        let path = write_stub(dir, rel, text);
        symbols.define_str(qname, &path);
    }
    // One dummy SWC-sourced definition flips the catalog out of thin
    // mode (see `check_generated_scripts`): name resolution then
    // diagnoses against the (otherwise stub-only) catalog.
    symbols.define_str("flash.display.Sprite", "/nonexistent/playerglobal.swc");
    symbols
}

fn compile_mxml(text: &str) -> Result<LinkInput, String> {
    compile_mxml_with_adapter(text, &MxmlAdapter::new())
}

fn compile_mxml_with_adapter(text: &str, mxml: &MxmlAdapter) -> Result<LinkInput, String> {
    let dir = scratch("main");
    let mut symbols = seeded_symbols(&dir);
    let (asc, css, swc) = (AscAdapter::new(), CssAdapter::new(), SwcAdapter::new());
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler, mxml, &swc, &css],
        &mut bench,
    );
    let mut pre = NoPreLink;
    let roots = vec![Source::inline("Main.mxml", mime::MXML, text)];
    driver
        .compile(roots, &mut symbols, &mut pre)
        .map_err(|e| e.to_string())
}

const HEAD: &str = r#"<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark" xmlns:mx="library://ns.adobe.com/flex/mx">"#;

fn app(inner: &str) -> String {
    format!("{HEAD}{inner}</s:Application>")
}

fn block(line_text: &str, message: &str) -> String {
    format!("Main.mxml(1):  Error: {message}\n\n{line_text}\n")
}

#[test]
fn designlayer_script_var_conflicts_inherited() {
    let text = app("<fx:DesignLayer><fx:Script>var x;</fx:Script></fx:DesignLayer>");
    let err = compile_mxml(&text).expect_err("1152 conflict");
    assert_eq!(
        err,
        block(
            &text,
            "A conflict exists with inherited definition mx.core:UIComponent.x in namespace public mx.core:IFlexDisplayObject mx.core:IVisualElement."
        ),
        "{err}"
    );
}

#[test]
fn root_script_undefined_binary_duplicates_each_diagnostic() {
    let text = app("<fx:Script><![CDATA[var s = a & b < c;]]></fx:Script>");
    let err = compile_mxml(&text).expect_err("undefined + coercion");
    let one_pass = [
        "Access of undefined property a.",
        "Access of undefined property b.",
        "Access of undefined property c.",
        "Implicit coercion of a value of type Boolean to an unrelated type Number.",
    ]
    .iter()
    .map(|msg| block(&text, msg))
    .collect::<Vec<_>>()
    .join("\n");
    assert_eq!(err, format!("{one_pass}\n{one_pass}"), "{err}");
}

#[test]
fn bare_undefined_member_init_deduplicates_to_one() {
    let text = app("<fx:Script><![CDATA[var s = nosuchvar123;]]></fx:Script>");
    let err = compile_mxml(&text).expect_err("undefined load");
    assert_eq!(
        err,
        block(&text, "Access of undefined property nosuchvar123."),
        "{err}"
    );
}

#[test]
fn multiline_script_maps_to_body_line() {
    let text = format!(
        "{HEAD}\n<fx:Script><![CDATA[\nvar s = nosuchvar123;\n]]></fx:Script>\n</s:Application>"
    );
    let err = compile_mxml(&text).expect_err("undefined load");
    assert_eq!(
        err,
        "Main.mxml(3):  Error: Access of undefined property nosuchvar123.\n\nvar s = nosuchvar123;\n",
        "{err}"
    );
}

#[test]
fn typed_bool_member_reports_incompatible_default_and_coercion() {
    let text = app("<fx:Script><![CDATA[var s:Number = true;]]></fx:Script>");
    let err = compile_mxml(&text).expect_err("typed literal mismatch");
    assert_eq!(
        err,
        format!(
            "{}\n{}",
            block(
                &text,
                "Incompatible default value of type Boolean where Number is expected."
            ),
            block(
                &text,
                "Implicit coercion of a value of type Boolean to an unrelated type Number."
            )
        ),
        "{err}"
    );
}

#[test]
fn script_function_undefined_call_errors_once() {
    let text = app("<fx:Script>function f():void { nosuch123(); }</fx:Script>");
    let err = compile_mxml(&text).expect_err("undefined call");
    assert_eq!(
        err,
        block(&text, "Call to a possibly undefined method nosuch123."),
        "{err}"
    );
}

#[test]
fn valid_script_has_no_diagnostics() {
    let text = app(
        "<fx:Script>public var greeting:String = \"hi\"; public function f():void { greeting = \"x\"; }</fx:Script>",
    );
    let link = compile_mxml(&text).expect("valid script compiles");
    let unit = &link.units[0];
    assert!(unit.diags.is_empty(), "{:?}", unit.diags);
}

#[test]
fn private_script_diagnostics_are_ignored() {
    // Everything inside `<fx:Private>` is skipped by the reference
    // scanner (`MxmlScanner.java:300-313`): neither the inherited
    // conflict for `x` nor the undefined load surfaces.
    let text = app(
        "<fx:Private><fx:Script><![CDATA[var x; var s = nosuchvar123;]]></fx:Script></fx:Private>",
    );
    let link = compile_mxml(&text).expect("private script compiles clean");
    let joined = link.units[0].diags.texts().collect::<Vec<_>>().join("\n");
    assert!(!joined.contains("nosuchvar123"), "{joined}");
    assert!(!joined.contains("conflict exists"), "{joined}");
}

#[test]
fn public_script_referencing_private_only_var_is_undefined() {
    // The generated class no longer declares `secret` (the scanner
    // skips the Private subtree, `MxmlScanner.java:300-313`), so the
    // generated-Script ASC analysis reports the bare load undefined
    // (`kError_UnfoundProperty`, 1120) — reference-verified end to end
    // on the stacked gramres-asc base.
    let text = app("<fx:Script><![CDATA[var q:int = secret;]]></fx:Script>\
         <fx:Private><fx:Script><![CDATA[var secret:int = 1;]]></fx:Script></fx:Private>");
    let err = compile_mxml(&text).expect_err("private-only var is undefined");
    assert_eq!(
        err,
        block(&text, "Access of undefined property secret."),
        "{err}"
    );
}

#[test]
fn public_script_referencing_private_only_id_is_undefined() {
    // Component ids declared only inside `<fx:Private>` never become
    // generated members, so a public Script load of the id is
    // undefined in the generated class.
    let text = app(
        "<fx:Script><![CDATA[function f():void { btn.label = \"x\"; }]]></fx:Script>\
         <fx:Private><s:Button id=\"btn\"/></fx:Private>",
    );
    let err = compile_mxml(&text).expect_err("private-only id is undefined");
    assert!(err.contains("Access of undefined property btn."), "{err}");
}

#[test]
fn script_constructor_definition_is_multiple_constructor_error() {
    // The generated constructor is seen first; a constructor-shaped
    // Script function after it is `MultipleConstructorDefs`
    // (`SyntaxTreeEvaluator.java:118-137`), in Flex `CompilerMessage`
    // single-space formatting, pre-empting ASC diagnostics.
    let text = app(
        "<fx:Script><![CDATA[var s:Boolean;\npublic function Main() { s = true; }]]></fx:Script>",
    );
    let err = compile_mxml(&text).expect_err("script constructor is a second constructor");
    assert!(
        err.contains(
            "Error: Multiple constructor definitions found. Constructor may not be defined in <Script/> code."
        ),
        "{err}"
    );
    assert!(
        !err.contains("Access of undefined"),
        "constructor error pre-empts ASC diagnostics: {err}"
    );
}

#[test]
fn two_script_blocks_same_function_is_duplicate() {
    // Reference ASC over the merged generated class
    // (`ImplementationCompiler.java:296-348`): the second block's
    // function collides with the first block's definition.
    let text = format!(
        "{HEAD}\n<fx:Script><![CDATA[ function a():void {{}} ]]></fx:Script>\n<fx:Script><![CDATA[ function a():void {{}} ]]></fx:Script>\n</s:Application>"
    );
    let err = compile_mxml(&text).expect_err("duplicate function across blocks");
    assert_eq!(
        err,
        "Main.mxml(3):  Error: Duplicate function definition.\n\n<fx:Script><![CDATA[ function a():void {} ]]></fx:Script>\n",
        "{err}"
    );
}

#[test]
fn two_script_blocks_disjoint_functions_compile_clean() {
    let text = format!(
        "{HEAD}\n<fx:Script><![CDATA[ function a():void {{}} ]]></fx:Script>\n<fx:Script><![CDATA[ function b():void {{}} ]]></fx:Script>\n</s:Application>"
    );
    compile_mxml(&text).expect("disjoint blocks compile");
}

#[test]
fn two_script_blocks_same_var_conflicts() {
    let text = format!(
        "{HEAD}\n<fx:Script><![CDATA[ var aa:int = 1; ]]></fx:Script>\n<fx:Script><![CDATA[ var aa:int = 2; ]]></fx:Script>\n</s:Application>"
    );
    let err = compile_mxml(&text).expect_err("duplicate var across blocks");
    assert_eq!(
        err,
        "Main.mxml(3):  Error: A conflict exists with definition aa in namespace internal.\n\n<fx:Script><![CDATA[ var aa:int = 2; ]]></fx:Script>\n",
        "{err}"
    );
}

#[test]
fn var_then_function_same_name_is_incompatible_override() {
    let text = format!(
        "{HEAD}\n<fx:Script><![CDATA[ var aa:int = 1; ]]></fx:Script>\n<fx:Script><![CDATA[ function aa():void {{}} ]]></fx:Script>\n</s:Application>"
    );
    let err = compile_mxml(&text).expect_err("var/function collision");
    assert!(err.contains("Error: Incompatible override."), "{err}");
    assert!(
        err.contains("Error: Duplicate function definition."),
        "{err}"
    );
}

#[test]
fn function_then_var_same_name_conflicts() {
    let text = format!(
        "{HEAD}\n<fx:Script><![CDATA[ function aa():void {{}} ]]></fx:Script>\n<fx:Script><![CDATA[ var aa:int = 1; ]]></fx:Script>\n</s:Application>"
    );
    let err = compile_mxml(&text).expect_err("function/var collision");
    assert!(
        err.contains("Error: A conflict exists with definition aa in namespace internal."),
        "{err}"
    );
}

#[test]
fn same_block_duplicate_function_errors() {
    let text =
        app("<fx:Script><![CDATA[ function a():void {} function a():void {} ]]></fx:Script>");
    let err = compile_mxml(&text).expect_err("duplicate function in one block");
    assert!(
        err.contains("Error: Duplicate function definition."),
        "{err}"
    );
}

#[test]
fn script_var_binding_warns_unable_to_detect_after_lint() {
    // `DataBindingFirstPassEvaluator`: the root segment of a
    // non-[Bindable] Script var warns by its own name, after the
    // ASC lint warnings (`ImplementationCompiler.java:296-348`).
    let text = format!(
        "{HEAD}\n<fx:Script><![CDATA[ var s:String = \"hi\"; ]]></fx:Script>\n<s:Label text=\"{{s}}\"/>\n</s:Application>"
    );
    let link = compile_mxml(&text).expect("warning-only compile");
    let diags = &link.units[0].diags.list;
    let scoped = diags
        .iter()
        .position(|d| d.text.contains("will be scoped to the default namespace"))
        .expect("scoped lint warning");
    let binding = diags
        .iter()
        .position(|d| {
            d.text
                .contains("Data binding will not be able to detect assignments to \"s\"")
        })
        .expect("binding assignment warning");
    assert!(scoped < binding, "lint before binding warnings: {diags:?}");
}

#[test]
fn unqualified_script_var_warns_scoped_and_untyped() {
    let text = app("<fx:Script>var s = 1;</fx:Script>");
    let link = compile_mxml(&text).expect("valid script compiles");
    let unit = &link.units[0];
    let joined = unit.diags.texts().collect::<Vec<_>>().join("\n");
    assert!(
        joined.contains(
            "var 's' will be scoped to the default namespace: Main: internal.  It will not be visible outside of this package."
        ),
        "{joined}"
    );
    assert!(
        joined.contains("variable 's' has no type declaration."),
        "{joined}"
    );
    // Reference order: the no-type warning precedes the scoped-to-
    // namespace warning on the same binding (`LintEvaluator.java`
    // `kWarning_NoTypeDecl` at `:1785-1786`, before
    // `kWarning_MissingNamespaceDecl` at `:1828`).
    let no_type = joined
        .find("variable 's' has no type declaration.")
        .expect("no-type warning");
    let scoped = joined
        .find("var 's' will be scoped to the default namespace")
        .expect("scoped warning");
    assert!(no_type < scoped, "{joined}");
}
