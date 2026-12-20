// SPDX-License-Identifier: LGPL-3.0-or-later
//! `--replace` spec parsing: SWF path plus optional expected class.
use ash_transplant_lib::spec::{Replace, parse_replace_spec};

#[test]
fn bare_path_and_last_colon_class_parse() {
    // A bare path means no expected class.
    assert_eq!(
        parse_replace_spec("fresh.swf"),
        Ok(Replace {
            swf: "fresh.swf".to_string(),
            class: None,
        })
    );
    assert_eq!(
        parse_replace_spec("fresh.swf:com.foo.Bar"),
        Ok(Replace {
            swf: "fresh.swf".to_string(),
            class: Some("com.foo.Bar".to_string()),
        })
    );
    // Extra colons stay in the path; only the last one splits.
    assert_eq!(
        parse_replace_spec("a:b.swf:com.C"),
        Ok(Replace {
            swf: "a:b.swf".to_string(),
            class: Some("com.C".to_string()),
        })
    );
}

#[test]
fn malformed_specs_error() {
    assert!(parse_replace_spec("").is_err());
    assert!(parse_replace_spec(":com.foo.Bar").is_err()); // empty path
    assert!(parse_replace_spec("fresh.swf:").is_err()); // empty class
}
