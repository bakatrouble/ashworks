// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-280 layer-2 heuristic tests (fixture in
//! `rename_identifiers_test`).

use super::rename_identifiers_test::{as_map, fixture_swf};
use ffdec_lib::flash::identifiers_deobfuscation::swf_rename::{
    IdentifierRenameMode, is_valid_avm2_name, rename_swf_identifiers,
};

#[test]
fn heuristic_names_use_evidence() {
    let mut swf = fixture_swf();
    let report = rename_swf_identifiers(&mut swf, IdentifierRenameMode::Heuristic);
    let map = as_map(&report);
    // Superclass Sprite (taken by the real Sprite
    // string, so numbered from _1).
    assert_eq!(map.get("9Class").map(String::as_str), Some("Sprite_1"));
    assert_eq!(map.get("8Other").map(String::as_str), Some("Sprite_2"));
    // Field type decapitalized.
    assert_eq!(map.get("9field").map(String::as_str), Some("textField"));
    // Getter/setter pair: setter "value" taken, suffix.
    assert_eq!(map.get("9get").map(String::as_str), Some("value_1"));
    // Event handler registration.
    assert_eq!(map.get("9handler").map(String::as_str), Some("onClick"));
    // Sanitized originals.
    assert_eq!(map.get("bad name").map(String::as_str), Some("bad_name"));
    assert_eq!(map.get("9lives").map(String::as_str), Some("lives"));
    assert_eq!(map.get("9bad").map(String::as_str), Some("bad"));
    for replacement in map.values() {
        assert!(
            replacement.split('.').all(is_valid_avm2_name),
            "{replacement}"
        );
    }
    // Values are unique.
    let mut values: Vec<&String> = map.values().collect();
    values.sort();
    values.dedup();
    assert_eq!(values.len(), map.len());
}
