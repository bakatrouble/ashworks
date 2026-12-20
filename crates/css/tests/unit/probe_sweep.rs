//! Java probe adaptations for `sweep-value-probe`,
//! `sweep-css-handler-probe` and the CSS parts of `sweep-misc-probe`:
//! `Import`/`ClassReference` value equality (`Import.java:47-59`,
//! `ClassReference.java:31-51`), `StyleRule` selector text
//! (`StyleRule.java:33-54`), `StyleSelector.toString` ancestor and
//! condition rendering (`StyleSelector.java:60-80`,
//! `StyleCondition.java:38-49`), `MediaList` query joining
//! (`MediaList.java:38-73`), `StyleDeclaration` empty-block predicates
//! (`StyleDeclaration.java:142-165`) and the `StyleDocumentHandler`
//! nested-at-rule arms (`StyleDocumentHandler.java:105-170`).
//!
//! Already covered elsewhere and not repeated: Batik media escaping
//! (`gen_advanced::media_list_rendering_matches_batik`), declaration
//! block media merging (`gen_effects`, `gen::advanced_grouping_and_media_merge`),
//! `@page`/`@import`/`@namespace` handling (`parse` tests) and
//! universal-subject clearing (`gen_advanced`).

use flex_css::r#gen::{build_style_defs, collect_imports};
use flex_css::{Declaration, Rule, parse_stylesheet};

fn advanced_decl<'a>(
    defs: &'a [flex_css::r#gen::StyleDefIr],
    subject: &str,
) -> &'a flex_css::r#gen::AdvancedDeclIr {
    defs.iter()
        .find(|def| def.subject == subject)
        .and_then(|def| def.declarations.first())
        .unwrap_or_else(|| panic!("missing declaration for {subject}"))
}

#[test]
fn import_equality_ignores_line_number() {
    // `Import.equals` compares the value only (`Import.java:54-59`)
    // and `hashCode` is the value hash, so two imports of the same
    // path at different lines are one import. The Rust analogue is
    // `collect_imports` dedup by path keeping the first line
    // (`ClassReference` values carry the same rule,
    // `ClassReference.java:35-44`).
    let sheet = parse_stylesheet(
        "Button { skinClass: ClassReference(\"mx.core.Foo\"); }\n\
         Panel { borderSkin: ClassReference(\"mx.core.Foo\"); }",
    );
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let defs = build_style_defs(&sheet, true);
    let imports = collect_imports(&defs);
    assert_eq!(imports.len(), 1, "{imports:?}");
    assert_eq!(imports[0].path, "mx.core.Foo");
    assert_eq!(imports[0].line, 1);
}

#[test]
fn class_reference_null_renders_as_null_value() {
    // `ClassReference.toString()` returns the value itself
    // (`ClassReference.java:52-55`); `ClassReference(null)` therefore
    // renders the bare `null` class expression and produces no
    // import (`StyleDef.vm` prints it; `extractImports` skips it).
    let sheet = parse_stylesheet("Button { skinClass: ClassReference(null); }");
    let defs = build_style_defs(&sheet, true);
    let decl = advanced_decl(&defs, "Button");
    let prop = &decl.blocks[0].props[0];
    assert_eq!(prop.value, "null");
    assert!(collect_imports(&defs).is_empty());
}

#[test]
fn style_rule_selector_texts_split_and_keep_line() {
    // `StyleRule.getSelectorText()`/`toString()`
    // (`StyleRule.java:33-54`): each comma-separated selector keeps
    // its own authored text; the rule line is the selector's line.
    let sheet = parse_stylesheet("Button,\nLabel { color: red; }\nPanel { color: blue; }");
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let first = sheet
        .rules
        .iter()
        .find_map(|rule| match rule {
            Rule::Style(style) if style.line == 1 => Some(style),
            _ => None,
        })
        .expect("first rule");
    let raws: Vec<&str> = first.selectors.iter().map(|s| s.raw.as_str()).collect();
    assert_eq!(raws, vec!["Button", "Label"]);
    let second = sheet
        .rules
        .iter()
        .find_map(|rule| match rule {
            Rule::Style(style) if style.line == 3 => Some(style),
            _ => None,
        })
        .expect("second rule");
    assert_eq!(second.selectors[0].raw, "Panel");
}

#[test]
fn selector_string_renders_ancestor_and_condition_kinds() {
    // `StyleSelector.toString()` (`StyleSelector.java:60-80`): the
    // ancestor chain joins with spaces, each node is its value plus
    // `StyleCondition.toString()` suffixes — `.class`, `#id`,
    // `:pseudo` (`StyleCondition.java:42-49`).
    let sheet = parse_stylesheet("Application Button.bold#main:up { color: red; }");
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let defs = build_style_defs(&sheet, true);
    let decl = advanced_decl(&defs, "Button");
    assert_eq!(decl.selector_text, "Application Button.bold#main:up");
    assert_eq!(decl.chain.len(), 2);
    assert_eq!(decl.chain[0].value, "Application");
    assert_eq!(decl.chain[1].value, "Button");
    assert_eq!(
        decl.chain[1].conditions,
        vec![
            ("class".to_string(), "bold".to_string()),
            ("id".to_string(), "main".to_string()),
            ("pseudo".to_string(), "up".to_string()),
        ]
    );
}

#[test]
fn empty_rule_has_no_properties_or_effect_styles() {
    // `StyleDeclaration.hasProperties()`/`hasEffectStyles()`
    // (`StyleDeclaration.java:145-165`): a declaration whose blocks
    // hold no properties reports false for both, even after a block
    // exists. The probe creates the block via `getDeclarationBlock`
    // and re-checks; the Rust IR builds the (empty) block eagerly.
    let sheet = parse_stylesheet("Button {}");
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let defs = build_style_defs(&sheet, true);
    let decl = advanced_decl(&defs, "Button");
    assert!(!decl.blocks.is_empty(), "block created: {decl:?}");
    assert!(
        decl.blocks
            .iter()
            .all(|block| block.props.is_empty() && block.effects.is_empty()),
        "{:?}",
        decl.blocks
    );
}

#[test]
fn media_list_queries_join_with_comma_space() {
    // `MediaList.toString()` (`MediaList.java:63-73`) joins queries
    // with `", "`; `MediaRule.queries` carries the prelude segments
    // (split on `and`, `atrules::split_media_queries`) and the
    // escaped rendering rejoins them. A comma list of bare media
    // types renders back verbatim.
    let sheet = parse_stylesheet("@media screen, print { Button { color: red; } }");
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let media = sheet
        .rules
        .iter()
        .find_map(|rule| match rule {
            Rule::Media(media) => Some(media),
            _ => None,
        })
        .expect("@media rule");
    assert_eq!(media.line, 1);
    assert_eq!(media.rules.len(), 1);
    let escaped = flex_css::r#gen::escape_media_list(&media.queries);
    assert_eq!(escaped, "screen, print");
}

#[test]
fn declaration_carries_name_value_and_line() {
    // `StyleProperty` getters (`StyleProperty.java:36-62`): name,
    // value and line number of the authored declaration. (The Java
    // `path` field — the containing stylesheet path — has no Rust
    // counterpart on `Declaration`; recorded as a gap.)
    let sheet = parse_stylesheet("\nButton {\n  color: red;\n}");
    let rule = sheet
        .rules
        .iter()
        .find_map(|rule| match rule {
            Rule::Style(style) => Some(style),
            _ => None,
        })
        .expect("style rule");
    let declaration: &Declaration = &rule.declarations[0];
    assert_eq!(declaration.name, "color");
    // Named colors normalize to `0xRRGGBB` at parse time; the
    // lowercase rendering is the gen layer's (`render_value`).
    assert_eq!(declaration.value.to_flex_string(), "0xFF0000");
    assert_eq!(declaration.line, 3);
    assert!(!declaration.important);
}

#[test]
fn nested_font_face_in_media_goes_top_level() {
    // `StyleDocumentHandler.startFontFace` with a current rule sets
    // the parent but still adds the rule top-level
    // (`StyleDocumentHandler.java:105-128`); `startMedia` does the
    // same ("at-rules are invalid inside @media", `:152-170`). The
    // Rust driver mirrors this: nested at-rules always land at the
    // top level of the sheet.
    let sheet = parse_stylesheet(
        "@media screen { @font-face { font-family: X; src: local(X); } \
         Button { color: red; } }",
    );
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let face = sheet.rules.iter().find_map(|rule| match rule {
        Rule::FontFace(face) => Some(face),
        _ => None,
    });
    assert_eq!(face.map(|f| f.family.as_deref()), Some(Some("X")));
    let media = sheet.rules.iter().find_map(|rule| match rule {
        Rule::Media(media) => Some(media),
        _ => None,
    });
    let media = media.expect("@media rule");
    assert_eq!(media.rules.len(), 1);
    assert_eq!(media.rules[0].selectors[0].raw, "Button");
}

#[test]
fn charset_at_rule_is_consumed_without_rule_or_warning() {
    // `StyleDocumentHandler.ignorableAtRule` is a no-op and `@charset`
    // never becomes a rule (`StyleDocumentHandler.java:93-95`); the
    // tokenizer consumes it. (Invalid-charset reporting via
    // `StyleSheetInvalidCharset` has no Rust counterpart — gap.)
    let sheet = parse_stylesheet("@charset \"UTF-8\";\nButton { color: red; }");
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    assert_eq!(sheet.rules.len(), 1);
    assert!(matches!(sheet.rules[0], Rule::Style(_)));
}
