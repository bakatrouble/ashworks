//! TLF field-attr conversion pins (follow-ups 67-69):
//! textDecoration cascade and dynamic-policy field
//! mapping over the landed static subset.

use super::text_run::{tlf_element, tlf_element_node};

/// Rule: TLF `textDecoration` (SDK `TextDecoration`:
/// none/underline) cascades like other char attrs:
/// underline carries as the classic `underline` run
/// attr, none is a no-op, other values gate at parse.
#[test]
fn tlf_text_decoration_cascades_to_underline_attr() {
    let element = tlf_element(
        "tlf-decoration-underline",
        r#"type="Point" editPolicy="readOnly""#,
        "",
        r#"<p><span textDecoration="underline">Hi</span></p>"#,
    );
    let text = element.text.expect("underline TLF converts");
    assert_eq!(
        text.runs[0].raw_attrs.get("underline").map(String::as_str),
        Some("true")
    );

    let element = tlf_element(
        "tlf-decoration-none",
        r#"type="Point" editPolicy="readOnly""#,
        "",
        r#"<p><span textDecoration="none">Hi</span></p>"#,
    );
    let text = element.text.expect("none TLF converts");
    assert!(!text.runs[0].raw_attrs.contains_key("underline"));

    let element = tlf_element(
        "tlf-decoration-invalid",
        r#"type="Point" editPolicy="readOnly""#,
        "",
        r#"<p><span textDecoration="blink">Hi</span></p>"#,
    );
    assert!(element.text.is_none(), "unknown decoration gates");
}

/// Rule: TLF readSelect (SDK `EditingMode`) converts
/// to a dynamic classic display field; multiline
/// carries as classic `lineType`, variableName and
/// maxChars carry as classic field attrs. readWrite
/// gates (corrective follow-up 69: editable input has
/// no landed classic equivalent — converting it to a
/// display field would silently drop editability).
/// Malformed maxChars gates at parse.
#[test]
fn tlf_dynamic_policies_convert_with_field_attrs() {
    // readWrite gates loudly (no editable-input path).
    let element = tlf_element(
        "tlf-dyn-rw-gate",
        r#"type="Point" editPolicy="readWrite" multiline="true" maxChars="7""#,
        "",
        r"<p><span>Hi</span></p>",
    );
    assert!(element.text.is_none(), "readWrite gates");

    // readSelect + multiline + variableName + maxChars.
    let element = tlf_element_node(
        "tlf-dyn-rs-field",
        r#"variableName="myVar""#,
        r#"type="Point" editPolicy="readSelect" multiline="true" maxChars="7""#,
        "",
        r"<p><span>Hi</span></p>",
    );
    let text = element.text.expect("readSelect TLF converts");
    assert!(text.dynamic, "readSelect is a dynamic field");
    assert_eq!(
        text.raw_attrs.get("lineType").map(String::as_str),
        Some("multiline")
    );
    assert_eq!(
        text.raw_attrs.get("variableName").map(String::as_str),
        Some("myVar")
    );
    assert_eq!(
        text.raw_attrs.get("maxCharacters").map(String::as_str),
        Some("7")
    );

    // readSelect converts dynamic without lineType.
    let element = tlf_element(
        "tlf-dyn-rs",
        r#"type="Point" editPolicy="readSelect""#,
        "",
        r"<p><span>Hi</span></p>",
    );
    let text = element.text.expect("readSelect TLF converts");
    assert!(text.dynamic, "readSelect is a dynamic field");
    assert!(!text.raw_attrs.contains_key("lineType"));

    // readOnly stays static (landed path).
    let element = tlf_element(
        "tlf-dyn-ro",
        r#"type="Point" editPolicy="readOnly""#,
        "",
        r"<p><span>Hi</span></p>",
    );
    assert!(!element.text.expect("readOnly converts").dynamic);

    // Malformed maxChars gates at parse.
    for (name, max) in [
        ("tlf-dyn-max-neg", "-1"),
        ("tlf-dyn-max-word", "abc"),
        ("tlf-dyn-max-big", "70000"),
    ] {
        let element = tlf_element(
            name,
            &format!(r#"type="Point" editPolicy="readSelect" maxChars="{max}""#),
            "",
            r"<p><span>Hi</span></p>",
        );
        assert!(element.text.is_none(), "{name} gates");
    }
}
