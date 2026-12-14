//! Effect-push repetition rules (Java `StyleDef` /
//! `StyleDeclaration` block merging).

use flex_css::r#gen::{CodegenOptions, build_style_defs, emit_style_def_class};
use flex_css::parse_stylesheet;

fn advanced_opts() -> CodegenOptions {
    CodegenOptions {
        advanced: true,
        allow_duplicate_default_style_declarations: false,
        module_name: "TestModule".to_string(),
        embed_total: 0,
    }
}

/// Java `StyleDef.processPropertyDescriptor` (StyleDef.java:566-569)
/// appends every `*Effect` property to the block's effect list with
/// no dedup, while the properties map overwrites by name
/// (StyleDef.java:575-578). Two rules for the same selector
/// therefore push the effect twice in generated `init`.
#[test]
fn repeated_selector_repeats_effect_pushes() {
    let sheet = parse_stylesheet(
        "Button { color: red; showEffect: Wipe; }\n\
         Button { color: blue; showEffect: Fade; }",
    );
    let defs = build_style_defs(&sheet, true);
    let button = defs.iter().find(|def| def.subject == "Button").unwrap();
    let decl = &button.declarations[0];
    assert_eq!(decl.blocks.len(), 1);
    assert_eq!(
        decl.blocks[0].effects,
        vec!["showEffect".to_string(), "showEffect".to_string()]
    );
    let color = decl.blocks[0]
        .props
        .iter()
        .find(|prop| prop.name == "color")
        .unwrap();
    assert_eq!(color.value, "0x0000ff");
    let out = emit_style_def_class("ButtonStyle", &sheet, &advanced_opts());
    assert_eq!(out.code.matches("effects.push(\"showEffect\")").count(), 2);
}

/// Java `StyleDeclaration.getDeclarationBlock`
/// (StyleDeclaration.java:207-232): a non-null media list always
/// creates a new block (never merged into the cached one); only
/// null-media blocks merge by selector key.
#[test]
fn repeated_media_rules_stay_separate_blocks() {
    let sheet = parse_stylesheet(
        "@media (os-platform: \"WIN\") { Button { color: red; showEffect: Wipe; } }\n\
         @media (os-platform: \"WIN\") { Button { color: blue; showEffect: Fade; } }",
    );
    let defs = build_style_defs(&sheet, true);
    let button = defs.iter().find(|def| def.subject == "Button").unwrap();
    let decl = &button.declarations[0];
    assert_eq!(decl.blocks.len(), 2, "{:?}", decl.blocks);
    for block in &decl.blocks {
        assert_eq!(block.effects, vec!["showEffect".to_string()]);
    }
}
