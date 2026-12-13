//! No-id `initialized(this, null)` publish gating (public API only).

use flex_mxml::{GenOptions, generate, parse};

#[test]
fn no_id_spark_fill_emits_no_initialized_call() {
    // Regression pin (candidate gate on the fxg initialized slice):
    // the no-id `initialized(this, null)` publish is fxg.views-only.
    // A spark fill's `<s:SolidColor/>` (mx.graphics, no id) must emit
    // neither `initialized` nor a document line, while the id'd
    // spark.primitives Rect keeps its `initialized(this, "rect1")`.
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Graphic><s:Rect id=\"rect1\" x=\"10\" y=\"10\" width=\"60\" height=\"60\">\
         <s:fill><s:SolidColor color=\"red\"/></s:fill>\
         </s:Rect></s:Graphic></s:Application>",
    )
    .unwrap();
    let out = generate(&doc, &GenOptions::new("", "RectBasic3"))
        .expect("spark Graphic fill must generate");
    assert!(
        out.code.contains("temp.initialized(this, \"rect1\")"),
        "{}",
        out.code
    );
    assert!(
        !out.code.contains("temp.initialized(this, null)"),
        "no-id mx.graphics fill must not publish via initialized:\n{}",
        out.code
    );
}

#[test]
fn no_id_fxg_view_emits_initialized_null() {
    // The proven fxg-14 shape: a no-id `fxg.views.*` element publishes
    // via `initialized(this, null)` (no trailing semicolon).
    use flex_mxml::r#gen::PackageClassCheck;
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:f=\"fxg.views.*\"><f:x0/></s:Application>",
    )
    .unwrap();
    let opts = GenOptions::new("", "FxgNoId")
        .with_package_classes(PackageClassCheck::new(|c: &str| c == "fxg.views.x0"));
    let out = generate(&doc, &opts).expect("fxg view must generate");
    assert!(
        out.code.contains("temp.initialized(this, null)"),
        "{}",
        out.code
    );
}
