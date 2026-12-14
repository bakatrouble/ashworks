//! Advanced style-def generation: bucket subjects, null-media clobber,
//! HashMap property order, fontFamily chains, media rendering.

use flex_css::r#gen::{
    CodegenOptions, build_style_defs, emit_style_module, font_face_embeds_with_path,
};
use flex_css::parse_stylesheet;

fn advanced_opts() -> CodegenOptions {
    CodegenOptions {
        advanced: true,
        allow_duplicate_default_style_declarations: false,
        module_name: "TestModule".to_string(),
        embed_total: 0,
    }
}

/// Java `StyleModule.addAdvancedSelectorToStyleDef`
/// (`StyleModule.java:535-560`): the bucket key maps a `"*"` subject to
/// `"global"`, but the `StyleDef` keeps the first-seen subject value
/// (`"*"` for class/id/universal selectors, `"global"` only when a
/// `global` selector created the bucket). `StyleModule.vm:275-279`
/// emits the `stylesRoot` reset only when that subject is `"global"`.
#[test]
fn advanced_global_bucket_subject_is_first_seen() {
    let sheet =
        parse_stylesheet(".c { color: red; }\nButton { color: blue; }\nglobal { color: green; }");
    let defs = build_style_defs(&sheet, true);
    assert_eq!(defs.len(), 2, "{defs:?}");
    assert_eq!(defs[0].subject, "*");
    assert_eq!(defs[1].subject, "Button");
    let texts: Vec<&str> = defs[0]
        .declarations
        .iter()
        .map(|decl| decl.selector_text.as_str())
        .collect();
    assert_eq!(texts, vec![".c", "global"]);
    let out = emit_style_module(&sheet, &advanced_opts(), None);
    assert!(!out.code.contains("unloadGlobal = true;"), "{}", out.code);

    let sheet = parse_stylesheet("global { color: green; }\n.c { color: red; }");
    let defs = build_style_defs(&sheet, true);
    assert_eq!(defs.len(), 1, "{defs:?}");
    assert_eq!(defs[0].subject, "global");
    let out = emit_style_module(&sheet, &advanced_opts(), None);
    assert_eq!(out.code.matches("unloadGlobal = true;").count(), 1);
}

/// Java `StyleDef.addAdvancedDeclaration` (`StyleDef.java:189-210`):
/// a later null-media declaration clobbers same-named properties in
/// every earlier block of the same selector (media blocks included);
/// a later media declaration never clobbers earlier blocks.
#[test]
fn advanced_null_media_clobbers_earlier_blocks() {
    let sheet = parse_stylesheet(
        "@media (a: 1) { Button { color: red; fontSize: 9px; } }\n\
         Button { color: blue; }",
    );
    let defs = build_style_defs(&sheet, true);
    let button = defs.iter().find(|def| def.subject == "Button").unwrap();
    let decl = &button.declarations[0];
    assert_eq!(decl.blocks.len(), 2);
    let media = &decl.blocks[0];
    assert!(media.media.is_some());
    let color = media.props.iter().find(|p| p.name == "color").unwrap();
    assert_eq!(color.value, "0x0000ff");
    assert!(media.props.iter().any(|p| p.name == "fontSize"));

    let sheet =
        parse_stylesheet("Button { color: blue; }\n@media (a: 1) { Button { color: red; } }");
    let defs = build_style_defs(&sheet, true);
    let button = defs.iter().find(|def| def.subject == "Button").unwrap();
    let decl = &button.declarations[0];
    let plain = &decl.blocks[0];
    assert!(plain.media.is_none());
    assert_eq!(
        plain
            .props
            .iter()
            .find(|p| p.name == "color")
            .unwrap()
            .value,
        "0x0000ff"
    );
}

/// Java block properties live in a `HashMap`
/// (`StyleDeclarationBlock.java:60-65`, load factor 0.75, capacity
/// 16 doubling): the template emits them in bucket order, not source
/// order. Expected sequences computed with the JDK8 spread model
/// (resize at the 13th put for the 14-property sheet).
#[test]
fn property_emission_follows_java_hashmap_order() {
    let sheet = parse_stylesheet(
        "Button { font-size: 12px; padding-top: 3; opacity: 0.75; color: red; \
         font-family: Verdana; enabled: true; visible: false; corner-radius: 4; \
         background-alpha: 0.5; }",
    );
    let out = emit_style_module(&sheet, &advanced_opts(), None);
    let order: Vec<&str> = out
        .code
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            line.strip_prefix("style.mx_internal::setLocalStyle('")
                .and_then(|rest| rest.split('\'').next())
        })
        .collect();
    assert_eq!(
        order,
        vec![
            "fontFamily",
            "visible",
            "color",
            "fontSize",
            "backgroundAlpha",
            "paddingTop",
            "opacity",
            "enabled",
            "cornerRadius"
        ]
    );

    let sheet = parse_stylesheet(
        "Button { color: red; background-color: blue; border-color: green; \
         border-thickness: 2; font-size: 12px; font-family: Verdana; \
         font-weight: bold; padding-top: 1; padding-left: 2; margin-top: 3; \
         margin-left: 4; opacity: 0.5; visible: true; enabled: false; }",
    );
    let out = emit_style_module(&sheet, &advanced_opts(), None);
    let order: Vec<&str> = out
        .code
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            line.strip_prefix("style.mx_internal::setLocalStyle('")
                .and_then(|rest| rest.split('\'').next())
        })
        .collect();
    assert_eq!(
        order,
        vec![
            "backgroundColor",
            "borderColor",
            "visible",
            "color",
            "enabled",
            "marginLeft",
            "borderThickness",
            "fontFamily",
            "fontSize",
            "paddingTop",
            "opacity",
            "paddingLeft",
            "fontWeight",
            "marginTop"
        ]
    );
}

/// Java `StyleDef.processFontFamily` (`StyleDef.java:550-559`) walks
/// the whole lexical chain via `Descriptor.getIdentAsString`
/// (`Descriptor.java:212-244`): idents/strings concatenated, commas
/// bare. `Times New Roman` (three idents) collapses with no separator.
#[test]
fn font_family_value_is_ident_chain_string() {
    let sheet = parse_stylesheet("Button { font-family: \"Verdana\", sans-serif; }");
    let defs = build_style_defs(&sheet, true);
    let prop = &defs[0].declarations[0].blocks[0].props[0];
    assert_eq!(prop.name, "fontFamily");
    assert_eq!(prop.value, "\"Verdana,sans-serif\"");

    let sheet = parse_stylesheet("Button { font-family: Times New Roman, serif; }");
    let defs = build_style_defs(&sheet, true);
    let prop = &defs[0].declarations[0].blocks[0].props[0];
    assert_eq!(prop.value, "\"TimesNewRoman,serif\"");

    let sheet = parse_stylesheet("Button { font-family: 'Courier New', monospace; }");
    let out = emit_style_module(&sheet, &advanced_opts(), None);
    assert!(
        out.code
            .contains("setLocalStyle('fontFamily', \"Courier New,monospace\");"),
        "{}",
        out.code
    );
}

/// Batik media rendering (`Parser.parseMediaQuery` :591-657,
/// `CSSSACMediaQuery.toString`, `CSSSACMediaExpression`): `only`
/// dropped, `not` kept, expressions joined with ` and `, feature
/// values rendered as lexical chains (dimensions via Java float
/// formatting, strings double-quoted). Port segments arrive
/// `and`-split; the renderer rejoins before splitting queries.
#[test]
fn media_list_rendering_matches_batik() {
    use flex_css::r#gen::escape_media_list;
    let cases: Vec<(Vec<&str>, &str)> = vec![
        (vec!["(os-platform: \"WIN\")"], r#"(os-platform:\"WIN\")"#),
        (
            vec!["screen", "(min-width: 100px)"],
            "screen and (min-width:100.0px)",
        ),
        (vec!["only screen", "(color)"], "screen and (color)"),
        (
            vec!["not screen", "(resolution: 2dppx)"],
            "not screen and (resolution:2.0dppx)",
        ),
        (vec!["(a: 1), (b: \"x\")"], r#"(a:1), (b:\"x\")"#),
        (
            vec!["(min-width:100px) and (max-width: 200px)"],
            "(min-width:100.0px) and (max-width:200.0px)",
        ),
    ];
    for (segments, want) in cases {
        let owned: Vec<String> = segments.iter().copied().map(String::from).collect();
        assert_eq!(escape_media_list(&owned), want, "{segments:?}");
    }
}

/// Java `Descriptor.getIdentAsString` (`Descriptor.java:212-249`) walks
/// the lexical chain: `SAC_INTEGER` appends, `SAC_REAL`/`SAC_FUNCTION`
/// throw `IllegalStateException` (skipped), `SAC_URI` appends its
/// string; `StyleDef.processFontFamily` (`StyleDef.java:550-559`)
/// wraps the result in raw double quotes.
#[test]
fn font_family_ident_walk_skips_real_and_appends_uri() {
    let sheet = parse_stylesheet("Button { font-family: 1.5, Verdana; }");
    let defs = build_style_defs(&sheet, true);
    let prop = &defs[0].declarations[0].blocks[0].props[0];
    assert_eq!(prop.value, "\",Verdana\"");

    let sheet = parse_stylesheet("Button { font-family: url(abc), Verdana; }");
    let defs = build_style_defs(&sheet, true);
    let prop = &defs[0].declarations[0].blocks[0].props[0];
    assert_eq!(prop.value, "\"abc,Verdana\"");

    let sheet = parse_stylesheet("Button { font-family: 'a\"b', Verdana; }");
    let defs = build_style_defs(&sheet, true);
    let prop = &defs[0].declarations[0].blocks[0].props[0];
    assert_eq!(prop.value, "\"a\"b,Verdana\"");
}

/// Java `StyleModule.addAdvancedSelectorToStyleDef`
/// (`StyleModule.java:541-550`) clears a `"*"` subject value to `""`
/// only on the subject (rightmost) selector; ancestor universal
/// selectors keep `"*"` (`StyleSelector.toString`).
#[test]
fn ancestor_universal_selector_keeps_star_value() {
    let sheet = parse_stylesheet("*.c Button { color: red; }");
    let defs = build_style_defs(&sheet, true);
    let decl = &defs[0].declarations[0];
    assert_eq!(decl.selector_text, "*.c Button");
    assert_eq!(decl.chain[0].value, "*");

    let sheet = parse_stylesheet("Button *.c { color: red; }");
    let defs = build_style_defs(&sheet, true);
    let decl = &defs[0].declarations[0];
    assert_eq!(decl.selector_text, "Button .c");
    assert_eq!(decl.chain[1].value, "");
}

/// Java `StyleModule.addFontFaceRule` (`StyleModule.java:833-870`)
/// keeps only the first `@font-face` per (family, bold, italic)
/// (`FontFaceRule.getRule`, `FontFaceRule.java:556-575`), whatever
/// sources later duplicates carry.
#[test]
fn font_face_rules_dedup_by_family_bold_italic() {
    let sheet = parse_stylesheet(
        "@font-face { font-family: Dup; src: url(a.ttf); }\n\
         @font-face { font-family: Dup; src: url(b.ttf); }\n\
         global { color: red; }",
    );
    let embeds = font_face_embeds_with_path(&sheet, Some("/x/Main.css"));
    assert_eq!(embeds.len(), 1, "{embeds:?}");
    assert!(
        embeds[0]
            .attrs
            .iter()
            .any(|(k, v)| k == "source" && v.ends_with("a.ttf")),
        "{:?}",
        embeds[0].attrs
    );
}

/// Java `FontFaceRule.getFlashType` (`FontFaceRule.java:415-440`)
/// reads `advanced-anti-aliasing` first and `getCompactFontFormat`
/// (`:442-455`) reads `embed-as-cff` second; both feed `initialize`
/// embed params (`:121-131`) hashed into the mangled prop name.
#[test]
fn font_face_hash_includes_descriptor_aliases() {
    let mangled = |css: &str| {
        let sheet = parse_stylesheet(css);
        font_face_embeds_with_path(&sheet, Some("/x/Main.css"))[0]
            .prop_name
            .clone()
    };
    let plain = mangled("@font-face { font-family: H; src: url(f.ttf); }");
    assert_ne!(
        mangled("@font-face { font-family: H; src: url(f.ttf); advanced-anti-aliasing: true; }"),
        plain
    );
    assert_ne!(
        mangled("@font-face { font-family: H; src: url(f.ttf); embed-as-cff: true; }"),
        plain
    );
}

#[test]
fn conditions_and_effects() {
    let sheet = parse_stylesheet(
        "@namespace mx \"library://ns.adobe.com/flex/mx\";\n\
         Button.bold:up { color: red; showEffect: Wipe; }\n\
         mx|Application#main { color: blue; }",
    );
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let defs = build_style_defs(&sheet, true);
    let button = defs.iter().find(|def| def.subject == "Button").unwrap();
    let decl = &button.declarations[0];
    assert_eq!(
        decl.chain[0].conditions,
        vec![
            ("class".to_string(), "bold".to_string()),
            ("pseudo".to_string(), "up".to_string()),
        ]
    );
    assert_eq!(decl.blocks[0].effects, vec!["showEffect".to_string()]);
}
