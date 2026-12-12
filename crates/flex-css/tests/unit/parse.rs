use flex_css::{
    Declaration, FlexElement, FontSource, Rule, StyleRule, StyleSheet, SubjectEntry,
    check_stylesheet, group_by_subject, parse_stylesheet, rule_matches,
};

/// The real fixture: `frameworks/tests/basicTests/BasicTests.css`.
const BASIC_TESTS: &str = include_str!(
    "../../../../apache-flex-sdk-4.16.1-src/frameworks/tests/basicTests/BasicTests.css"
);

fn declaration<'a>(rule: &'a StyleRule, name: &str) -> &'a Declaration {
    rule.declarations
        .iter()
        .find(|declaration| declaration.name == name)
        .unwrap_or_else(|| panic!("missing declaration {name}"))
}

fn style_rule<'a>(sheet: &'a StyleSheet, selector: &str) -> &'a StyleRule {
    sheet
        .rules
        .iter()
        .filter_map(|rule| match rule {
            Rule::Style(style) => Some(style),
            _ => None,
        })
        .find(|rule| rule.selectors.iter().any(|styled| styled.raw == selector))
        .unwrap_or_else(|| panic!("missing rule {selector}"))
}

#[test]
fn basic_tests_namespaces() {
    let sheet = parse_stylesheet(BASIC_TESTS);
    assert_eq!(sheet.namespaces.len(), 2);
    assert_eq!(sheet.namespaces[0].prefix, None);
    assert_eq!(sheet.namespaces[0].uri, "library://ns.adobe.com/flex/spark");
    assert_eq!(sheet.namespaces[1].prefix.as_deref(), Some("mx"));
    assert_eq!(sheet.namespaces[1].uri, "library://ns.adobe.com/flex/mx");
}

#[test]
fn basic_tests_rule_counts() {
    let sheet = parse_stylesheet(BASIC_TESTS);
    let styles = sheet
        .rules
        .iter()
        .filter(|rule| matches!(rule, Rule::Style(_)))
        .count();
    let media = sheet
        .rules
        .iter()
        .filter(|rule| matches!(rule, Rule::Media(_)))
        .count();
    assert_eq!(styles, 12, "top-level style rules");
    assert_eq!(media, 1, "@media blocks");
    assert!(
        sheet.warnings.is_empty(),
        "unexpected warnings: {:?}",
        sheet.warnings
    );
}

#[test]
fn basic_tests_values_normalized() {
    let sheet = parse_stylesheet(BASIC_TESTS);
    let global = style_rule(&sheet, ".global");
    assert_eq!(
        declaration(global, "font-family").value.to_flex_string(),
        "\"Tahoma\""
    );
    assert_eq!(
        declaration(global, "font-size").value.to_flex_string(),
        "11"
    );
    assert_eq!(
        declaration(global, "color").value.to_flex_string(),
        "0x222222"
    );

    let button = style_rule(&sheet, "mx|Button");
    assert_eq!(
        declaration(button, "color").value.to_flex_string(),
        "0xFFFFFF"
    );
    assert_eq!(
        declaration(button, "font-weight").value.to_flex_string(),
        "\"bold\""
    );
    assert_eq!(
        declaration(button, "corner-radius").value.to_flex_string(),
        "8"
    );
    // Unknown properties are kept without warnings (Java parity).
    assert_eq!(declaration(button, "foo").value.to_flex_string(), "42");

    let grid = style_rule(&sheet, "mx|DataGrid");
    assert_eq!(
        declaration(grid, "alternating-row-colors")
            .value
            .to_flex_string(),
        "[0xFFFCEC, 0xFFF6E2]"
    );
    assert_eq!(
        declaration(grid, "border-style").value.to_flex_string(),
        "\"solid\""
    );
    assert_eq!(declaration(grid, "text-indent").value.to_flex_string(), "4");

    let slider = style_rule(&sheet, "mx|HSlider");
    assert_eq!(
        declaration(slider, "label-offset").value.to_flex_string(),
        "-3"
    );
    assert_eq!(
        declaration(slider, "track-highlight")
            .value
            .to_flex_string(),
        "true"
    );

    let menu = style_rule(&sheet, "mx|Menu");
    assert_eq!(
        declaration(menu, "openDuration").value.to_flex_string(),
        "250"
    );
}

#[test]
fn basic_tests_media_block() {
    let sheet = parse_stylesheet(BASIC_TESTS);
    let media = sheet
        .rules
        .iter()
        .find_map(|rule| match rule {
            Rule::Media(media) => Some(media),
            _ => None,
        })
        .expect("one @media block");
    assert_eq!(media.queries.len(), 2);
    assert!(media.queries[0].contains("os-platform"));
    assert!(media.queries[1].contains("application-dpi"));
    assert_eq!(media.rules.len(), 1);
    let combo = &media.rules[0];
    assert_eq!(combo.selectors[0].raw, "mx|ComboBox");
    assert_eq!(
        declaration(combo, "color").value.to_flex_string(),
        "0x111111"
    );
    assert_eq!(declaration(combo, "fontSize").value.to_flex_string(), "9");
}

#[test]
fn basic_tests_selectors_compile() {
    let sheet = parse_stylesheet(BASIC_TESTS);
    for rule in &sheet.rules {
        if let Rule::Style(style) = rule {
            for selector in &style.selectors {
                assert!(
                    selector.parcel.is_some(),
                    "selector failed to compile: {:?}",
                    selector.raw
                );
            }
        }
    }
    // Spot-check matching end to end on the real fixture.
    let button = style_rule(&sheet, "mx|Button");
    let element = FlexElement::new("Button").with_namespace("library://ns.adobe.com/flex/mx");
    assert!(rule_matches(&element, button));
    let global = style_rule(&sheet, ".global");
    let styled = FlexElement::new("Anything").with_classes(&["global"]);
    assert!(rule_matches(&styled, global));
}

#[test]
fn basic_tests_group_by_subject() {
    let sheet = parse_stylesheet(BASIC_TESTS);
    let groups = group_by_subject(&sheet);
    let subjects: Vec<&str> = groups.iter().map(|group| group.subject.as_str()).collect();
    assert!(subjects.contains(&"Button"));
    assert!(subjects.contains(&"ComboBox"));
    assert!(subjects.contains(&""));
    let global = groups.iter().find(|group| group.is_global).unwrap();
    assert!(
        global
            .entries
            .iter()
            .any(|entry| entry.selector == ".global")
    );
    let combo: Vec<&SubjectEntry<'_>> = groups
        .iter()
        .find(|group| group.subject == "ComboBox")
        .unwrap()
        .entries
        .iter()
        .collect();
    // Top-level rule plus the @media-nested one.
    assert_eq!(combo.len(), 2);
    assert!(combo.iter().any(|entry| entry.media.is_some()));
}

#[test]
fn at_rules_import_and_ignored() {
    let sheet = parse_stylesheet(
        "@import \"more.css\";\n\
         @import url(print.css);\n\
         @page { size: 1px; }\n\
         A { color: red; }",
    );
    let imports: Vec<&String> = sheet
        .rules
        .iter()
        .filter_map(|rule| match rule {
            Rule::Import(target) => Some(target),
            _ => None,
        })
        .collect();
    assert_eq!(imports, vec!["more.css", "print.css"]);
    assert!(
        sheet
            .rules
            .iter()
            .any(|rule| matches!(rule, Rule::IgnoredAtRule { name, .. } if name == "page")),
        "expected @page to be kept as IgnoredAtRule"
    );
}

#[test]
fn font_face_descriptors() {
    let sheet = parse_stylesheet(
        "@font-face {\n\
         \u{20}src: local(\"T-26 Typeka Mix\"), url(\"fonts/magda-extra\");\n\
         \u{20}fontFamily: \"TestFont\";\n\
         \u{20}fontWeight: bold;\n\
         \u{20}fontStyle: italic;\n\
         \u{20}embedAsCFF: true;\n\
         \u{20}unicode-range: \"U+0-7F\";\n\
         }",
    );
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let face = sheet
        .rules
        .iter()
        .find_map(|rule| match rule {
            Rule::FontFace(face) => Some(face),
            _ => None,
        })
        .expect("one @font-face rule");
    assert_eq!(face.family.as_deref(), Some("TestFont"));
    assert!(face.bold);
    assert!(face.italic);
    assert_eq!(
        face.sources,
        vec![
            FontSource::Local("T-26 Typeka Mix".to_string()),
            FontSource::Url("fonts/magda-extra".to_string()),
        ]
    );
    assert_eq!(face.extra.len(), 2);
}

#[test]
fn unsupported_selector_skips_rule_without_port_warning() {
    // The rule is still skipped, but the diagnostic comes from the
    // Batik-parity check (`check_stylesheet`), not from a port-only
    // `unsupported selector` sheet warning the reference never prints.
    let sheet = parse_stylesheet("A > B { color: red; }\n.ok { color: blue; }");
    assert_eq!(
        sheet
            .rules
            .iter()
            .filter(|rule| matches!(rule, Rule::Style(_)))
            .count(),
        1
    );
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let check = check_stylesheet(
        "A > B { color: red; }\n.ok { color: blue; }",
        false,
        0,
        "Main",
    );
    assert!(
        check.diags.iter().any(|diag| diag
            .message
            .contains("CSS selector type is not supported: 'A > B'")),
        "{:?}",
        check.diags
    );
}

#[test]
fn attribute_condition_warns_once_via_check() {
    // `s|Button[depth="3"]`: the reference warns once
    // (`ConditionTypeNotSupported`); the tolerant parser keeps the rule
    // compilable and emits no duplicate sheet warning.
    let css = "@namespace s \"library://ns.adobe.com/flex/spark\";\ns|Button[depth=\"3\"] { color: red; }";
    let sheet = parse_stylesheet(css);
    assert!(
        !sheet
            .warnings
            .iter()
            .any(|warning| warning.message.contains("unsupported selector")),
        "{:?}",
        sheet.warnings
    );
    let check = check_stylesheet(css, false, 0, "Main");
    assert!(
        check
            .diags
            .iter()
            .any(|diag| diag.message
                == "CSS selector condition type is not supported: '[depth=\"3\"]'"),
        "{:?}",
        check.diags
    );
}

#[test]
fn unsupported_value_skips_declaration_with_warning() {
    let sheet = parse_stylesheet("A { color: red; width: calc(1px); color: blue; }");
    let rule = style_rule(&sheet, "A");
    // The bad declaration is dropped, the good ones survive.
    assert_eq!(rule.declarations.len(), 2);
    assert!(
        rule.declarations
            .iter()
            .all(|declaration| declaration.name == "color")
    );
    assert_eq!(sheet.warnings.len(), 1);
    assert!(sheet.warnings[0].message.contains("calc"));
}

#[test]
fn important_and_value_forms() {
    let sheet = parse_stylesheet(
        "A {\n\
         \u{20}color: rgb(255, 0, 0) !important;\n\
         \u{20}background: #fff;\n\
         \u{20}icon: url(icons/a.png);\n\
         \u{20}skin: Embed(source=\"a.swf\");\n\
         \u{20}pause: 2s;\n\
         }",
    );
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let rule = style_rule(&sheet, "A");
    let color = declaration(rule, "color");
    assert_eq!(color.value.to_flex_string(), "0xFF0000");
    assert!(color.important);
    assert_eq!(
        declaration(rule, "background").value.to_flex_string(),
        "0xFFFFFF"
    );
    assert_eq!(
        declaration(rule, "icon").value.to_flex_string(),
        "\"icons/a.png\""
    );
    assert_eq!(
        declaration(rule, "skin").value.to_flex_string(),
        "Embed(source = \"a.swf\")"
    );
    assert_eq!(declaration(rule, "pause").value.to_flex_string(), "120");
}

#[test]
fn unresolved_prefix_warns_but_stays_matchable() {
    let sheet = parse_stylesheet("nope|Button { color: red; }");
    assert_eq!(sheet.warnings.len(), 1);
    assert!(sheet.warnings[0].message.contains("namespace prefix"));
    let rule = style_rule(&sheet, "nope|Button");
    assert!(rule.selectors[0].parcel.is_some());
}

#[test]
fn malformed_namespace_warns() {
    let sheet = parse_stylesheet("@namespace a b c;\nA { color: red; }");
    assert!(sheet.namespaces.is_empty());
    assert_eq!(sheet.warnings.len(), 1);
    assert_eq!(
        sheet
            .rules
            .iter()
            .filter(|rule| matches!(rule, Rule::Style(_)))
            .count(),
        1
    );
}
