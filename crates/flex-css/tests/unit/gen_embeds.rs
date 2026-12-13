//! StyleDef embed emission order: Java HashMap bucket order over
//! prop names in the generated `_Styles` class (v16/v21 probes).

use flex_css::r#gen::{CodegenOptions, collect_embeds_from_sheet, emit_style_def_class};
use flex_css::parse_stylesheet;

fn advanced_opts() -> CodegenOptions {
    CodegenOptions {
        advanced: true,
        allow_duplicate_default_style_declarations: false,
        module_name: "TestModule".to_string(),
    }
}

#[test]
fn style_def_class_bucket_orders_resolved_embeds() {
    // Pre-resolved embeds (the `_Styles` production shape): the emitted
    // embed vars follow Java HashMap bucket order over prop names, not
    // declaration order (v16/v21 trait-order probes).
    let sheet = parse_stylesheet(
        "Button { icon: Embed(source=\"a.png\", _resolvedSource=\"/x/a.png\"); }\n\
         ToggleButton { icon: Embed(source=\"b.jpg\", _resolvedSource=\"/x/b.jpg\"); }\n\
         .c75 { background-image: Embed(source=\"c.gif\", _resolvedSource=\"/x/c.gif\"); }",
    );
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let collected = collect_embeds_from_sheet(&sheet, None);
    assert_eq!(collected.len(), 3, "{collected:?}");
    let keys: Vec<String> = collected.iter().map(|e| e.prop_name.clone()).collect();
    let expected: Vec<String> = flex_css::java_hash::hashmap_iteration_order(&keys)
        .into_iter()
        .map(|i| keys[i].clone())
        .collect();
    assert_ne!(expected, keys, "probe names must reorder: {keys:?}");
    let out = emit_style_def_class("ButtonStyle", &sheet, &advanced_opts());
    let emitted: Vec<String> = out
        .code
        .lines()
        .filter_map(|line| line.trim().strip_prefix("private static var "))
        .filter_map(|rest| rest.strip_suffix(":Class;"))
        .map(str::to_string)
        .collect();
    assert_eq!(emitted, expected, "{}", out.code);
}
