//! spec.json extractor tests.

use golden_harness::spec::{json_bool, json_int, json_str, json_windows};

#[test]
fn json_extractors() {
    let spec = "{\"a\": \"x\", \"b\": 42, \"c\": false, \"d\": null, \"e\": [[1, 2]]}";
    assert_eq!(json_str(spec, "a").as_deref(), Some("x"));
    assert_eq!(json_str(spec, "d"), None);
    assert_eq!(json_int(spec, "b"), Some(42));
    assert_eq!(json_int(spec, "d"), None);
    assert_eq!(json_bool(spec, "c"), Some(false));
    assert_eq!(json_bool(spec, "a"), None);
    assert_eq!(json_windows(spec, "e"), vec![(1, 2)]);
    assert!(json_windows(spec, "d").is_empty());
}
