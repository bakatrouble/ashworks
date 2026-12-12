//! Fixture tests over real SDK stylesheets (compile-only, no player).
//!
//! - `frameworks/tests/basicTests/BasicTests.css` (157 lines): the primary
//!   Flex CSS subset fixture (`@namespace` × 2, 12 style rules, 1 `@media`).
//! - `frameworks/projects/spark/defaults.css` + `mx/defaults.css`: the
//!   framework theme defaults (single default `@namespace` each).
//! - `samples/themes/spark_*/spark_*.css` (5 files): minimal theme skins.

use flex_css::{Rule, group_by_subject, parse_stylesheet};

const BASIC_TESTS: &str =
    include_str!("../../../apache-flex-sdk-4.16.1-src/frameworks/tests/basicTests/BasicTests.css");
const SPARK_DEFAULTS: &str =
    include_str!("../../../apache-flex-sdk-4.16.1-src/frameworks/projects/spark/defaults.css");
const MX_DEFAULTS: &str =
    include_str!("../../../apache-flex-sdk-4.16.1-src/frameworks/projects/mx/defaults.css");
const SPARK_COBALT: &str = include_str!(
    "../../../apache-flex-sdk-4.16.1-src/samples/themes/spark_cobalt/spark_cobalt.css"
);
const SPARK_DESERT: &str = include_str!(
    "../../../apache-flex-sdk-4.16.1-src/samples/themes/spark_desert/spark_desert.css"
);
const SPARK_GRAPHITE: &str = include_str!(
    "../../../apache-flex-sdk-4.16.1-src/samples/themes/spark_graphite/spark_graphite.css"
);
const SPARK_SAGE: &str =
    include_str!("../../../apache-flex-sdk-4.16.1-src/samples/themes/spark_sage/spark_sage.css");
const SPARK_SKY: &str =
    include_str!("../../../apache-flex-sdk-4.16.1-src/samples/themes/spark_sky/spark_sky.css");

/// Every style selector in a fixture must compile to `parcel_selectors` and
/// produce no warnings: these files define the supported subset.
fn assert_clean(name: &str, css: &str, namespaces: usize, styles: usize) {
    let sheet = parse_stylesheet(css);
    assert_eq!(
        sheet.namespaces.len(),
        namespaces,
        "{name}: namespace count"
    );
    let mut count = 0;
    for rule in &sheet.rules {
        if let Rule::Style(style) = rule {
            count += 1;
            for selector in &style.selectors {
                assert!(
                    selector.parcel.is_some(),
                    "{name}: selector failed to compile: {:?}",
                    selector.raw
                );
            }
        }
    }
    assert_eq!(count, styles, "{name}: style rule count");
    assert!(
        sheet.warnings.is_empty(),
        "{name}: unexpected warnings: {:?}",
        sheet.warnings
    );
}

#[test]
fn basic_tests_css() {
    assert_clean("BasicTests.css", BASIC_TESTS, 2, 12);
}

#[test]
fn spark_defaults_css() {
    assert_clean("spark/defaults.css", SPARK_DEFAULTS, 1, 45);
    // Spot-check a `ClassReference` value and a compound selector.
    let sheet = parse_stylesheet(SPARK_DEFAULTS);
    let button = sheet
        .rules
        .iter()
        .filter_map(|rule| match rule {
            Rule::Style(style) => Some(style),
            _ => None,
        })
        .find(|style| {
            style
                .selectors
                .iter()
                .any(|selector| selector.raw == "Button.emphasized")
        })
        .expect("Button.emphasized rule");
    let skin = button
        .declarations
        .iter()
        .find(|declaration| declaration.name == "skinClass")
        .expect("skinClass declaration");
    assert_eq!(
        skin.value.to_flex_string(),
        "ClassReference(\"spark.skins.spark.DefaultButtonSkin\")"
    );
}

#[test]
fn mx_defaults_css() {
    assert_clean("mx/defaults.css", MX_DEFAULTS, 1, 77);
}

#[test]
fn spark_sample_themes() {
    assert_clean("spark_cobalt.css", SPARK_COBALT, 2, 4);
    assert_clean("spark_desert.css", SPARK_DESERT, 2, 4);
    assert_clean("spark_graphite.css", SPARK_GRAPHITE, 2, 5);
    assert_clean("spark_sage.css", SPARK_SAGE, 2, 4);
    assert_clean("spark_sky.css", SPARK_SKY, 2, 2);
    // Bare `global` type selector + comma group from the cobalt theme.
    let sheet = parse_stylesheet(SPARK_COBALT);
    let groups = group_by_subject(&sheet);
    assert!(groups.iter().any(|group| group.subject == "global"));
    let panels: Vec<_> = groups
        .iter()
        .filter(|group| group.subject == "Panel" || group.subject == "TitleWindow")
        .collect();
    assert_eq!(panels.len(), 2);
}
