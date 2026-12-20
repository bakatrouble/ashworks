//! Golden test: one English compiler error message, formatted through the
//! generated catalog. The expected string is the blessed literal — any
//! change to the template, the parser, or the formatter fails this test.

use flex_localization::format_en;

#[test]
fn golden_invalid_component_name_en() {
    let got = format_en(
        "compiler.css.CssCompiler.InvalidComponentName",
        &[("name", "spark.components.Button")],
    )
    .expect("catalog must contain compiler.css.CssCompiler.InvalidComponentName");
    let blessed = "Invalid component name 'spark.components.Button': \
                   component name must be legal ActionScript class name.";
    assert_eq!(got, blessed);
}
