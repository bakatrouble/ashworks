// SPDX-License-Identifier: LGPL-3.0-or-later
//! `--replace` spec parsing: SWF path plus optional expected class.
use abc_transplant::spec::{parse_replace_spec, Replace};

#[test]
fn bare_path_means_no_expected_class() {
    assert_eq!(
        parse_replace_spec("fresh.swf"),
        Ok(Replace {
            swf: "fresh.swf".to_string(),
            class: None,
        })
    );
}

#[test]
fn last_colon_splits_class() {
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
