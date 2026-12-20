//! ABC summary walking: header, pool census, method names, body
//! byte ranges and keys, malformed payloads.

use ash_inspect::abc_summary::parse_abc;

use crate::fixture::{BODY0_CODE, rich_abc};

#[test]
fn rich_abc_summary() {
    let data = rich_abc(BODY0_CODE);
    let summary = parse_abc(&data);
    assert_eq!(summary.error, None);
    assert_eq!(summary.minor, 16);
    assert_eq!(summary.major, 46);
    assert_eq!(summary.len, data.len());
    assert_eq!(summary.pool.strings, 3);
    assert_eq!(summary.pool.namespaces, 1);
    assert_eq!(summary.pool.multinames, 1);
    assert_eq!(summary.method_count, 3);
    assert_eq!(summary.script_count, 1);
    assert_eq!(summary.class_count, 0);
    assert_eq!(summary.body_count, 2);
    let names: Vec<Option<&str>> = summary.methods.iter().map(|m| m.name.as_deref()).collect();
    assert_eq!(
        names,
        vec![Some("Main"), Some("doInit"), Some("helper")],
        "method names resolved through the string pool"
    );
    assert!(summary.sections.iter().any(|s| s.name == "bodies"));
    assert!(summary.sections.iter().any(|s| s.name == "methods"));
}

#[test]
fn body_ranges_and_keys() {
    let data = rich_abc(BODY0_CODE);
    let summary = parse_abc(&data);
    assert_eq!(summary.bodies.len(), 2);
    let body0 = &summary.bodies[0];
    assert_eq!(body0.method_index, 1);
    assert_eq!(body0.method_name.as_deref(), Some("doInit"));
    assert_eq!(body0.code_len, BODY0_CODE.len());
    assert_eq!(
        &data[body0.code_offset..body0.code_offset + body0.code_len],
        BODY0_CODE,
        "code_offset points at the bytecode"
    );
    assert_eq!(body0.key(0), "abc0:body0:method1:doInit");
    assert_eq!(body0.key(3), "abc3:body0:method1:doInit");
    let body1 = &summary.bodies[1];
    assert_eq!(body1.method_name.as_deref(), Some("helper"));
    assert_eq!(body1.key(0), "abc0:body1:method2:helper");
    assert_eq!(body1.offset, body0.end(), "bodies are contiguous");
    assert_eq!(body1.end(), data.len(), "last body ends at payload end");
    assert!(body0.total_len > body0.code_len, "exception record counted");
}

#[test]
fn malformed_abc_is_error_not_panic() {
    let empty = parse_abc(&[]);
    assert!(empty.error.is_some());
    let short = parse_abc(&[0x10, 0x00]);
    assert!(short.error.is_some());
    let garbage = parse_abc(&[0xFF; 64]);
    assert!(garbage.error.is_some());
    let full = rich_abc(BODY0_CODE);
    let truncated = parse_abc(&full[..full.len() / 2]);
    assert!(
        truncated.error.is_some(),
        "half an ABC is reported, not fatal"
    );
}
