//! `java_order`: JDK8 `HashSet` iteration order for report externals.

use flex_linker::hashset_capacity;
use flex_linker::link_report::{hashset_order, java_string_hash};

#[test]
fn java_string_hash_matches_jdk() {
    assert_eq!(java_string_hash(""), 0);
    assert_eq!(java_string_hash("a"), 97);
    // Classic collision pair: "Aa" and "BB" both hash to 2112.
    assert_eq!(java_string_hash("Aa"), 2112);
    assert_eq!(java_string_hash("BB"), 2112);
    assert_eq!(java_string_hash("AS3"), 65089);
}

#[test]
fn capacity_follows_hashmap_growth() {
    assert_eq!(hashset_capacity(0), 16);
    assert_eq!(hashset_capacity(12), 16);
    assert_eq!(hashset_capacity(13), 32);
    assert_eq!(hashset_capacity(467), 1024);
    assert_eq!(hashset_capacity(769), 2048);
}

/// The measured reference order for the smallest blessed case
/// (`as3-v-accessors-00`: `flash.display:Sprite`, `AS3`, `Object`) is the
/// bucket walk at capacity 1024 (playerglobal 10.2 = 467 extern defs), not
/// insertion or lexical order.
#[test]
fn externals_follow_reference_bucket_walk() {
    let ids = vec![
        "AS3".to_string(),
        "Object".to_string(),
        "flash.display:Sprite".to_string(),
    ];
    assert_eq!(
        hashset_order(ids, 467),
        vec![
            "flash.display:Sprite".to_string(),
            "AS3".to_string(),
            "Object".to_string()
        ]
    );
}

/// Equal buckets keep the caller's order (stable): `"Aa"`/`"BB"` share
/// `String.hashCode`, hence a bucket, at every capacity.
#[test]
fn equal_buckets_keep_input_order() {
    let forward = vec!["Aa".to_string(), "BB".to_string()];
    assert_eq!(hashset_order(forward.clone(), 2), forward);
    let backward = vec!["BB".to_string(), "Aa".to_string()];
    assert_eq!(hashset_order(backward.clone(), 2), backward);
}
