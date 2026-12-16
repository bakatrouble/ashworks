//! `_Styles` block order: sheets emit in encounter (input) order
//! (phase-out: formerly the Java `PreLink.locateStyleDefaults`
//! sheet `HashSet` bucket walk over `<p><name>.swc$defaults.css`
//! keys); subject buckets keep first-encounter order within a
//! sheet (`StyleModule` `LinkedHashMap` semantics).

use std::collections::{HashMap, HashSet};

const MX_NS: &str = "library://ns.adobe.com/flex/mx";
const SPARK_NS: &str = "library://ns.adobe.com/flex/spark";

fn manifest() -> HashMap<(String, String), String> {
    let mut manifest: HashMap<(String, String), String> = HashMap::new();
    for (uri, name, qualified) in [
        (MX_NS, "CursorManager", "mx.managers.CursorManager"),
        (MX_NS, "Panel", "mx.containers.Panel"),
        (MX_NS, "PanelDark", "mx.containers.PanelDark"),
        (MX_NS, "Skinny", "mx.containers.Skinny"),
        (SPARK_NS, "Skinny", "spark.components.Skinny"),
        (SPARK_NS, "Button", "spark.components.Button"),
    ] {
        manifest.insert((uri.to_string(), name.to_string()), qualified.to_string());
    }
    manifest
}

fn reachable() -> HashSet<String> {
    [
        "mx.managers.CursorManager",
        "mx.containers.Panel",
        "mx.containers.PanelDark",
        "mx.containers.Skinny",
        "spark.components.Skinny",
        "spark.components.Button",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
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

/// Position of a selector comment (`// <selector>`) in the body.
fn at(code: &str, selector: &str) -> usize {
    code.find(&format!("// {selector}\n"))
        .unwrap_or_else(|| panic!("selector {selector} missing:\n{code}"))
}

fn sheet(origin: &str, text: &str) -> (String, String, Vec<String>, usize) {
    (origin.to_string(), text.to_string(), Vec::new(), 1)
}

const FRAMEWORK_SHEET: &str = "@namespace mx \"library://ns.adobe.com/flex/mx\";\n\
     mx|CursorManager { color: #111111; }";
const MX_SHEET: &str = "@namespace mx \"library://ns.adobe.com/flex/mx\";\n\
     mx|Panel { color: #222222; }";
const SPARK_SHEET: &str = "@namespace s \"library://ns.adobe.com/flex/spark\";\n\
     s|Skinny { color: #333333; }";

#[test]
fn sheet_order_is_encounter_order() {
    // Encounter order (the caller's unit order) decides sheet order
    // in every permutation, mirroring mx-root vs spark-root
    // references. Each case pins the full selector order.
    let cases = [
        // framework, spark, mx
        (
            &[
                ("/j/framework.swc", FRAMEWORK_SHEET),
                ("/j/spark.swc", SPARK_SHEET),
                ("/j/mx.swc", MX_SHEET),
            ],
            [
                "mx.managers.CursorManager",
                "spark.components.Skinny",
                "mx.containers.Panel",
            ],
        ),
        // mx encounter first
        (
            &[
                ("/t52/mx.swc", MX_SHEET),
                ("/t52/framework.swc", FRAMEWORK_SHEET),
                ("/t52/spark.swc", SPARK_SHEET),
            ],
            [
                "mx.containers.Panel",
                "mx.managers.CursorManager",
                "spark.components.Skinny",
            ],
        ),
        // spark encounter first
        (
            &[
                ("/t52/spark.swc", SPARK_SHEET),
                ("/t52/framework.swc", FRAMEWORK_SHEET),
                ("/t52/mx.swc", MX_SHEET),
            ],
            [
                "spark.components.Skinny",
                "mx.managers.CursorManager",
                "mx.containers.Panel",
            ],
        ),
    ];
    for (input, expected) in cases {
        let sheets: Vec<_> = input
            .iter()
            .map(|(origin, text)| sheet(origin, text))
            .collect();
        let code = body(&sheets, true);
        assert!(
            at(&code, expected[0]) < at(&code, expected[1])
                && at(&code, expected[1]) < at(&code, expected[2]),
            "expected encounter order {expected:?}:\n{code}"
        );
    }
}

#[test]
fn advanced_blocks_follow_subject_bucket_encounter_order() {
    // One sheet, selectors interleaved across buckets. Java buckets
    // (`StyleModule.java:85`, `StylesContainer.java:542-551`): the
    // PanelDark bucket is created first (its `.em` declaration joins
    // it later), then the shared `global` bucket (`global` + class
    // only), then Skinny — not the old (global, class, type) grouping.
    let text = "@namespace mx \"library://ns.adobe.com/flex/mx\";\n\
         mx|PanelDark { color: #111111; }\n\
         global { color: #222222; }\n\
         mx|Skinny { color: #333333; }\n\
         .foo { color: #444444; }\n\
         mx|PanelDark.em { color: #555555; }";
    let sheets = vec![sheet("/j/framework.swc", text)];
    let code = body(&sheets, true);
    let dark = at(&code, "mx.containers.PanelDark");
    let dark_em = at(&code, "mx.containers.PanelDark.em");
    let global = at(&code, "global");
    let foo = at(&code, ".foo");
    let skinny = at(&code, "mx.containers.Skinny");
    assert!(
        dark < dark_em && dark_em < global && global < foo && foo < skinny,
        "expected PanelDark, PanelDark.em, global, .foo, Skinny:\n{code}"
    );
}
