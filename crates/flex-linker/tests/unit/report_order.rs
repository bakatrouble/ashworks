//! Batch 1 (`plan-parity-phaseout.md`): link-report element order is
//! deterministic sorted order, independent of input sequence, with
//! content preserved exactly (dedup, non-link ids dropped).

use flex_linker::{LinkReport, ReportScript, render_link_report};

fn make(pres: &[&str], exts: &[&str], missing: &[&str]) -> LinkReport {
    LinkReport {
        scripts: vec![ReportScript {
            name: "a.as".to_string(),
            modtime: 0,
            size: 1,
            optimized_size: 1,
            defs: vec!["z".to_string(), "a".to_string(), "z".to_string()],
            pres: pres.iter().map(std::string::ToString::to_string).collect(),
            deps: vec!["y".to_string(), "b".to_string()],
        }],
        externals: exts.iter().map(std::string::ToString::to_string).collect(),
        missing: missing
            .iter()
            .map(std::string::ToString::to_string)
            .collect(),
    }
}

#[test]
fn render_sorts_all_element_kinds_regardless_of_input_order() {
    let forward = render_link_report(&make(
        &["Object", "mx.core:UIComponent"],
        &["flash.display:Sprite", "AS3"],
        &["nope:B", "nope:A"],
    ));
    let shuffled = render_link_report(&make(
        &["mx.core:UIComponent", "Object", "Object"],
        &["AS3", "flash.display:Sprite", "flash.display:*"],
        &["nope:A", "nope:B"],
    ));
    assert_eq!(forward, shuffled, "{forward}\n---\n{shuffled}");
    for needle in [
        "<def id=\"a\" />",
        "<def id=\"z\" />",
        "<pre id=\"Object\" />",
        "<pre id=\"mx.core:UIComponent\" />",
        "<dep id=\"b\" />",
        "<dep id=\"y\" />",
        "<ext id=\"AS3\" />",
        "<ext id=\"flash.display:Sprite\" />",
        "<missing id=\"nope:A\" />",
        "<missing id=\"nope:B\" />",
    ] {
        assert!(forward.contains(needle), "missing {needle} in:\n{forward}");
    }
    let pos = |needle: &str| forward.find(needle).expect("present");
    assert!(pos("<pre id=\"Object\"") < pos("<pre id=\"mx.core:UIComponent\""));
    assert!(pos("<ext id=\"AS3\"") < pos("<ext id=\"flash.display:Sprite\""));
    assert!(pos("<missing id=\"nope:A\"") < pos("<missing id=\"nope:B\""));
    assert_eq!(forward.matches("<def id=\"z\"").count(), 1);
    assert!(!forward.contains("flash.display:*"), "{forward}");
}

#[test]
fn render_never_drops_or_invents_elements() {
    // Negative case: an id present in exactly one input order must
    // change the output (sorting must not mask content changes).
    let base = render_link_report(&make(&["Object"], &["AS3"], &[]));
    let changed = render_link_report(&make(&["Object"], &["AS3", "Error"], &[]));
    assert_ne!(base, changed);
    assert!(changed.contains("<ext id=\"Error\" />"), "{changed}");
    assert!(!base.contains("Error"), "{base}");
}
