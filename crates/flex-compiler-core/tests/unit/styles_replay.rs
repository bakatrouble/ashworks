//! PreLink pass-replay + theme-sheet rules for the `_Styles` body
//! (Java `flex2.tools.PreLink.java:394-405,429`,
//! `StylesContainer.loadDefaultStyles:783-822`,
//! `StyleDef.processPropertyDescriptor:566-578`).

use std::collections::{HashMap, HashSet};

fn manifest() -> HashMap<(String, String), String> {
    let mut manifest: HashMap<(String, String), String> = HashMap::new();
    manifest.insert(
        (
            "library://ns.adobe.com/flex/mx".to_string(),
            "Panel".to_string(),
        ),
        "mx.containers.Panel".to_string(),
    );
    manifest
}

fn reachable() -> HashSet<String> {
    ["mx.containers.Panel".to_string()].into_iter().collect()
}

fn body(sheets: &[(String, String, Vec<String>, usize)], advanced: bool) -> String {
    flex_compiler_core::codegen::styles_body(&flex_compiler_core::codegen::StyleBodyInput {
        class_name: "_App_Styles",
        sheets,
        manifest: &manifest(),
        reachable: &reachable(),
        advanced,
    })
    .code
}

const PANEL_EFFECTS: &str = "@namespace mx \"library://ns.adobe.com/flex/mx\";\n\
     mx|Panel { resizeEndEffect: \"Dissolve\"; resizeStartEffect: \"Dissolve\"; \
     borderStyle: \"alphaVal\"; }";

#[test]
fn styles_body_replay_duplicates_effect_pushes_per_pass() {
    // Java: the SWC sheet parses 1 + 2 times by the pass-2 regeneration
    // (PreLink.java:394-405 accumulates the defaults list per pass), and
    // StyleDef appends *Effect styles per occurrence (StyleDef.java:566-569)
    // while the properties map overwrites by name (lines 575-578).
    for advanced in [true, false] {
        let sheets = vec![(
            "/x/mx.swc".to_string(),
            PANEL_EFFECTS.to_string(),
            Vec::new(),
            3,
        )];
        let code = body(&sheets, advanced);
        assert_eq!(
            code.matches("effects.push(\"resizeEndEffect\")").count(),
            3,
            "advanced={advanced}: {code}"
        );
        assert_eq!(
            code.matches("effects.push(\"resizeStartEffect\")").count(),
            3,
            "advanced={advanced}: {code}"
        );
        // The property itself is set once (map overwrite), not per replay.
        assert_eq!(
            code.matches("\"alphaVal\"").count(),
            1,
            "advanced={advanced}: {code}"
        );
    }
}

#[test]
fn styles_body_theme_sheet_properties_reach_body() {
    // Java: theme sheets load after the SWC defaults and override them
    // (StylesContainer.java:812-822); the Spark theme carries
    // `mx|Panel { dropShadowVisible: true }` (themes/Spark/spark.css).
    let swc_sheet = "@namespace mx \"library://ns.adobe.com/flex/mx\";\n\
                     mx|Panel { borderStyle: \"alphaVal\"; }";
    let theme_sheet = "@namespace mx \"library://ns.adobe.com/flex/mx\";\n\
                       mx|Panel { dropShadowVisible: true; borderStyle: \"betaVal\"; }";
    let sheets = vec![
        (
            "/x/mx.swc".to_string(),
            swc_sheet.to_string(),
            Vec::new(),
            3,
        ),
        (
            "/x/themes/Spark/spark.css".to_string(),
            theme_sheet.to_string(),
            Vec::new(),
            2,
        ),
    ];
    for advanced in [true, false] {
        let code = body(&sheets, advanced);
        assert!(
            code.contains("dropShadowVisible"),
            "advanced={advanced}: {code}"
        );
        // Theme value wins over the SWC default for the shared property.
        assert!(code.contains("\"betaVal\""), "advanced={advanced}: {code}");
        assert!(
            !code.contains("\"alphaVal\""),
            "advanced={advanced}: {code}"
        );
    }
}
