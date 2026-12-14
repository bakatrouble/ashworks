use flex_css::r#gen::{
    CodegenOptions, build_style_defs, collect_embeds, collect_imports, create_type_name,
    dehyphenize, emit_font_face_rules, emit_style_def_class, emit_style_library, emit_style_module,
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

fn legacy_opts() -> CodegenOptions {
    CodegenOptions {
        advanced: false,
        allow_duplicate_default_style_declarations: false,
        module_name: "TestModule".to_string(),
        embed_total: 0,
    }
}

#[test]
fn dehyphenize_cases() {
    assert_eq!(dehyphenize("font-size"), "fontSize");
    assert_eq!(dehyphenize("color"), "color");
    assert_eq!(
        dehyphenize("alternating-row-colors"),
        "alternatingRowColors"
    );
}

#[test]
fn type_names() {
    assert_eq!(create_type_name("a.b.C"), "a_b_C");
    let sheet = parse_stylesheet("* { color: red; }");
    let defs = build_style_defs(&sheet, true);
    assert_eq!(defs.len(), 1);
    // Java `StyleDef` subject keeps the first-seen value `"*"`; only the
    // bucket key folds to `"global"` (`StyleModule.java:547-560`).
    assert_eq!(defs[0].subject, "*");
    assert_eq!(defs[0].type_name(), "global");
}

#[test]
fn advanced_grouping_and_media_merge() {
    let sheet = parse_stylesheet(
        "Button { color: red; }\n\
         Button.bold { color: blue; }\n\
         @media (a: 1) { Button { color: green; } }\n\
         Panel Button { color: white; }",
    );
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let defs = build_style_defs(&sheet, true);
    let button = defs.iter().find(|def| def.subject == "Button").unwrap();
    // "Button" (merged blocks: plain + media), "Button.bold", descendant.
    assert_eq!(button.declarations.len(), 3);
    let plain = button
        .declarations
        .iter()
        .find(|decl| decl.selector_text == "Button")
        .unwrap();
    assert_eq!(plain.blocks.len(), 2);
    assert!(plain.blocks.iter().any(|block| block.media.is_some()));
    let chained = button
        .declarations
        .iter()
        .find(|decl| decl.selector_text == "Panel Button")
        .unwrap();
    assert_eq!(chained.chain.len(), 2);
    assert_eq!(chained.chain[0].value, "Panel");
}

/// Java `StyleModule.addAdvancedSelectorToStyleDef`
/// (`StyleModule.java:535-560`): the bucket key maps a `"*"` subject to
/// `"global"`, but the `StyleDef` keeps the first-seen subject value
/// (`"*"` for class/id/universal selectors, `"global"` only when a
/// `global` selector created the bucket). `StyleModule.vm:275-279`
/// emits the `stylesRoot` reset only when that subject is `"global"`.
#[test]
fn advanced_global_bucket_subject_is_first_seen() {
    let sheet = parse_stylesheet(
        ".c { color: red; }\nButton { color: blue; }\nglobal { color: green; }",
    );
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
    assert!(
        !out.code.contains("unloadGlobal = true;"),
        "{}",
        out.code
    );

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

    let sheet = parse_stylesheet(
        "Button { color: blue; }\n@media (a: 1) { Button { color: red; } }",
    );
    let defs = build_style_defs(&sheet, true);
    let button = defs.iter().find(|def| def.subject == "Button").unwrap();
    let decl = &button.declarations[0];
    let plain = &decl.blocks[0];
    assert!(plain.media.is_none());
    assert_eq!(
        plain.props.iter().find(|p| p.name == "color").unwrap().value,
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
        (
            vec!["only screen", "(color)"],
            "screen and (color)",
        ),
        (
            vec!["not screen", "(resolution: 2dppx)"],
            "not screen and (resolution:2.0dppx)",
        ),
        (
            vec!["(a: 1), (b: \"x\")"],
            r#"(a:1), (b:\"x\")"#,
        ),
        (vec!["(min-width:100px) and (max-width: 200px)"], "(min-width:100.0px) and (max-width:200.0px)"),
    ];
    for (segments, want) in cases {
        let owned: Vec<String> = segments.iter().map(|s| s.to_string()).collect();
        assert_eq!(escape_media_list(&owned), want, "{segments:?}");
    }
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

#[test]
fn style_module_advanced_shape() {
    let sheet = parse_stylesheet(
        "@namespace mx \"library://ns.adobe.com/flex/mx\";\n\
         mx|Button.bold { color: red; }\n\
         @media (os-platform: \"WIN\") { mx|Button { color: blue; } }",
    );
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let out = emit_style_module(&sheet, &advanced_opts(), None);
    assert!(
        out.code
            .contains("public class TestModule extends ModuleBase implements IStyleModule")
    );
    assert!(
        out.code
            .contains("selector = new CSSSelector(\"Button\", conditions, selector);")
    );
    assert!(
        out.code
            .contains("condition = new CSSCondition(\"class\", \"bold\");")
    );
    assert!(out.code.contains("// Button.bold"));
    assert!(out.code.contains("selectorString = \"Button.bold\";"));
    assert!(
        out.code
            .contains("if (styleManager.acceptMediaList(\"(os-platform:\\\"WIN\\\")\"))")
    );
    assert!(
        out.code
            .contains("style.mx_internal::setLocalStyle('color', 0xff0000);")
    );
    assert!(
        out.code
            .contains("private function unloadStyleDeclarations():void")
    );
    // setLocalStyle lines carry css line mappings.
    assert!(!out.mappings.is_empty());
    assert!(out.mappings.iter().all(|mapping| mapping.css_line > 0));
}

#[test]
fn style_module_legacy_shape() {
    let sheet = parse_stylesheet(
        "Button { color: red; }\n\
         .special { color: blue; }\n\
         @media (a: 1) { Button { color: green; } }",
    );
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let out = emit_style_module(&sheet, &legacy_opts(), None);
    assert!(!out.code.contains("CSSCondition"));
    assert!(out.code.contains("selectorString = \"Button\";"));
    assert!(out.code.contains("selectorString = \".special\";"));
    // Legacy ignores @media entirely.
    assert!(!out.code.contains("acceptMediaList"));
    assert!(!out.code.contains("0x00FF00"));
}

#[test]
fn legacy_type_class_split() {
    let sheet = parse_stylesheet("Button.bold { color: red; }\nButton { color: blue; }");
    let defs = build_style_defs(&sheet, false);
    // `Button.bold` files under class subject "bold" (type dropped).
    assert!(
        defs.iter()
            .any(|def| def.subject == "bold" && !def.is_type_selector)
    );
    assert!(
        defs.iter()
            .any(|def| def.subject == "Button" && def.is_type_selector)
    );
}

#[test]
fn legacy_skips_advanced_selectors() {
    let sheet = parse_stylesheet("Panel Button { color: red; }\nButton#x { color: blue; }");
    let defs = build_style_defs(&sheet, false);
    assert!(defs.is_empty());
}

#[test]
fn imports_and_embeds() {
    let sheet = parse_stylesheet(
        "Button { skinClass: ClassReference(\"spark.skins.ButtonSkin\"); }\n\
         Panel { borderSkin: Embed(source = \"a.swf\"); }",
    );
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let defs = build_style_defs(&sheet, true);
    let imports = collect_imports(&defs);
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].path, "spark.skins.ButtonSkin");
    let embeds = collect_embeds(&defs, None);
    assert_eq!(embeds.len(), 1);
    assert_eq!(embeds[0].prop_name, "_embed_css_0");
    assert_eq!(
        embeds[0].attrs,
        vec![("source".to_string(), "a.swf".to_string())]
    );
    let module = emit_style_module(&sheet, &advanced_opts(), None);
    assert!(module.code.contains("import spark.skins.ButtonSkin;"));
    assert!(module.code.contains("[Embed(source='a.swf')]"));
    assert!(
        module
            .code
            .contains("private static var _embed_css_0:Class;")
    );
}

#[test]
fn class_reference_null_has_no_import() {
    let sheet = parse_stylesheet("Button { skinClass: ClassReference(null); }");
    let defs = build_style_defs(&sheet, true);
    assert!(collect_imports(&defs).is_empty());
}

#[test]
fn style_def_class_advanced_shape() {
    let sheet = parse_stylesheet(
        "Button { color: red; }\n\
         @media (a: \"b\") { Button { color: blue; } }",
    );
    let out = emit_style_def_class("ButtonStyle", &sheet, &advanced_opts());
    // StyleDef.vm renders two leading blank lines (template CRLF +
    // license comment); definition-help `pos` offsets count them.
    assert!(
        out.code.starts_with("\n\npackage "),
        "{:?}",
        &out.code[..20.min(out.code.len())]
    );
    assert!(out.code.contains("public class ButtonStyle"));
    assert!(out.code.contains("style.defaultFactory = function():void"));
    assert!(out.code.contains("this.color = 0xff0000;"));
    assert!(
        out.code
            .contains("mergedStyle = styleManager.getMergedStyleDeclaration(\"Button\");")
    );
    assert!(out.code.contains(
        "ObjectUtil.compare(new style.defaultFactory(), new mergedStyle.defaultFactory())"
    ));
    // No line mappings: StyleDef.vm interpolates without embedText.
    assert!(out.mappings.is_empty());
}

#[test]
fn style_def_class_legacy_shape() {
    let sheet = parse_stylesheet("Button { color: red; }");
    let out = emit_style_def_class("ButtonStyle", &sheet, &legacy_opts());
    assert!(
        out.code
            .contains("mergedStyle = styleManager.getStyleDeclaration(\"Button\");")
    );
    assert!(
        out.code
            .contains("if (mergedStyle == null || !mergedStyle.mx_internal::equals(style))")
    );
    assert!(!out.code.contains("CSSCondition"));
}

#[test]
fn allow_dup_variant() {
    let sheet = parse_stylesheet("Button { color: red; }");
    let opts = CodegenOptions {
        allow_duplicate_default_style_declarations: true,
        ..advanced_opts()
    };
    let out = emit_style_def_class("ButtonStyle", &sheet, &opts);
    assert!(
        out.code
            .contains("style = styleManager.getStyleDeclaration(\"Button\");")
    );
    assert!(!out.code.contains("ObjectUtil"));
}

#[test]
fn font_face_rules_shape() {
    let sheet = parse_stylesheet(
        "@font-face {\n\
         \u{20}src: url(\"fonts/a.ttf\");\n\
         \u{20}fontFamily: TestFont;\n\
         \u{20}fontWeight: bold;\n\
         }",
    );
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let out = emit_font_face_rules(&sheet);
    assert!(out.code.contains("public class _FontFaceRules"));
    assert!(
        out.code
            .contains("private static var _embed__font_TestFont_bold_normal:Class;")
    );
    assert!(
        out.code
            .contains("[Embed(fontFamily='TestFont', source='fonts/a.ttf', fontWeight='bold')]")
    );
    assert!(!out.code.contains("fontStyle="));
    assert!(
        out.code
            .contains("public static function init(fbs:IFlexModuleFactory):void")
    );
}

/// `@font-face` embed prop names carry the Java `AtEmbed` map hash
/// when the stylesheet path is known (`FontFaceRule.initialize`
/// params + `_file`/`_line`): pinned against the Java
/// `HashMap.hashCode` model for the local-source shape.
#[test]
fn font_face_embed_name_carries_atembed_hash() {
    let sheet = parse_stylesheet(
        "@font-face {\n\
         \u{20}src: local(\"Arial\");\n\
         \u{20}fontFamily: \"LocalFace456\";\n\
         }",
    );
    let mut opts = advanced_opts();
    opts.module_name = "Main".to_string();
    let out = emit_style_module(&sheet, &opts, Some("/tmp/x"));
    assert!(
        out.code.contains(
            "private static var _embed__font_LocalFace456_medium_normal_1312759897:Class;"
        ),
        "{}",
        out.code
    );
    assert!(
        out.code
            .contains("Font.registerFont(_embed__font_LocalFace456_medium_normal_1312759897);")
    );
}

#[test]
fn style_library_shape() {
    let sheet = parse_stylesheet("Button { skinClass: ClassReference(\"a.B\"); color: red; }");
    let out = emit_style_library(&sheet, &advanced_opts());
    assert!(out.code.contains("public class TestModule"));
    assert!(out.code.contains("import a.B;"));
    assert!(out.code.contains("[ExcludeClass]"));
}

#[test]
fn embed_positional_first_arg_is_source() {
    let sheet = parse_stylesheet("Button { icon: Embed(\"a.png\"); }");
    let defs = build_style_defs(&sheet, true);
    let embeds = collect_embeds(&defs, None);
    assert_eq!(embeds.len(), 1, "{embeds:?}");
    assert_eq!(
        embeds[0].attrs,
        vec![("source".to_string(), "a.png".to_string())]
    );
}

#[test]
fn embed_named_arg_without_spaces_is_source() {
    let sheet = parse_stylesheet("Button { icon: Embed(source=\"b.jpg\"); }");
    let defs = build_style_defs(&sheet, true);
    let embeds = collect_embeds(&defs, None);
    assert_eq!(embeds.len(), 1, "{embeds:?}");
    assert_eq!(
        embeds[0].attrs,
        vec![("source".to_string(), "b.jpg".to_string())]
    );
}

#[test]
fn embed_second_positional_arg_is_symbol() {
    let sheet = parse_stylesheet("Button { icon: Embed(\"c.gif\", \"sym\"); }");
    let defs = build_style_defs(&sheet, true);
    let embeds = collect_embeds(&defs, None);
    assert_eq!(embeds.len(), 1, "{embeds:?}");
    assert_eq!(
        embeds[0].attrs,
        vec![
            ("source".to_string(), "c.gif".to_string()),
            ("symbol".to_string(), "sym".to_string()),
        ]
    );
}
