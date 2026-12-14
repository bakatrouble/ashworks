//! `_Styles` block order (Java `PreLink.locateStyleDefaults` sheet
//! `HashSet`, `StyleModule` `LinkedHashMap` subject buckets).
//!
//! Hand-derived vectors: for origin `<p><name>.swc` the HashSet key is
//! `<p><name>.swc$defaults.css` (`SwcLazyReadArchive.java:74-75`,
//! `VirtualZipFile.java:199-202`); the JDK8 bucket is
//! `spread(hash) & 15` with spread `h ^ (h >>> 16)`:
//!
//! * `/j/`: mx.swc 0, experimental.swc 2, charts.swc 8,
//!   advancedgrids.swc 9, flatspark.swc 10, spark.swc 13,
//!   framework.swc 15.
//! * `/t52/`: framework.swc 6, mx.swc 8, spark.swc 8 (tie: input —
//!   unit-encounter — order decides).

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
fn sheet_order_is_java_hashset_bucket_order() {
    // Input order is deliberately not bucket order: `/j/` buckets are
    // mx 0 < spark 13 < framework 15, so the emitted type blocks must
    // come out mx, spark, framework regardless of sheet input order.
    let sheets = vec![
        sheet("/j/framework.swc", FRAMEWORK_SHEET),
        sheet("/j/spark.swc", SPARK_SHEET),
        sheet("/j/mx.swc", MX_SHEET),
    ];
    let code = body(&sheets, true);
    let panel = at(&code, "mx.containers.Panel");
    let skinny = at(&code, "spark.components.Skinny");
    let cursor = at(&code, "mx.managers.CursorManager");
    assert!(
        panel < skinny && skinny < cursor,
        "expected mx < spark < framework buckets:\n{code}"
    );
}

#[test]
fn sheet_order_bucket_tie_keeps_encounter_order() {
    // `/t52/` framework/mx/spark buckets are 6/8/8. Encounter order
    // (the caller's unit order) breaks the mx/spark tie both ways,
    // mirroring mx-root vs spark-root references.
    let mx_first = vec![
        sheet("/t52/mx.swc", MX_SHEET),
        sheet("/t52/framework.swc", FRAMEWORK_SHEET),
        sheet("/t52/spark.swc", SPARK_SHEET),
    ];
    let code = body(&mx_first, true);
    assert!(
        at(&code, "mx.managers.CursorManager") < at(&code, "mx.containers.Panel")
            && at(&code, "mx.containers.Panel") < at(&code, "spark.components.Skinny"),
        "mx encounter first:\n{code}"
    );
    let spark_first = vec![
        sheet("/t52/spark.swc", SPARK_SHEET),
        sheet("/t52/framework.swc", FRAMEWORK_SHEET),
        sheet("/t52/mx.swc", MX_SHEET),
    ];
    let code = body(&spark_first, true);
    assert!(
        at(&code, "mx.managers.CursorManager") < at(&code, "spark.components.Skinny")
            && at(&code, "spark.components.Skinny") < at(&code, "mx.containers.Panel"),
        "spark encounter first:\n{code}"
    );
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
