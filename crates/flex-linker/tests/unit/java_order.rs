//! `java_order`: JDK8 `HashSet` iteration order for report externals.

use flex_linker::link_report::{
    ext_java_order, hashset_capacity, hashset_capacity_from, hashset_order,
    hashset_order_with_capacity, java_string_hash,
};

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

/// A collection created with an explicit initial capacity keeps that table
/// until its own 0.75 threshold is crossed (the Java asset map at
/// `Assets.java:42` starts at 4, not the default 16).
#[test]
fn capacity_from_explicit_initial_capacity() {
    assert_eq!(hashset_capacity_from(4, 0), 4);
    assert_eq!(hashset_capacity_from(4, 3), 4);
    assert_eq!(hashset_capacity_from(4, 4), 8);
    assert_eq!(hashset_capacity_from(4, 12), 16);
    assert_eq!(hashset_capacity_from(4, 13), 32);
    assert_eq!(hashset_capacity_from(4, 24), 32);
    assert_eq!(hashset_capacity_from(4, 25), 64);
    // The default-capacity helper is the initial-capacity-16 case.
    assert_eq!(hashset_capacity_from(16, 13), hashset_capacity(13));
}

/// Explicit-capacity bucket walk: the same keys land in different buckets
/// as the table doubles, and equal buckets keep the caller's order.
#[test]
fn explicit_capacity_bucket_walk() {
    let ids = vec![
        "mx.skins.cursor.DragMove".to_string(),
        "mx.skins.cursor.DragCopy".to_string(),
        "mx.skins.cursor.DragLink".to_string(),
        "mx.skins.cursor.DragReject".to_string(),
        "mx.skins.cursor.BusyCursor".to_string(),
    ];
    assert_eq!(
        hashset_order_with_capacity(ids.clone(), 16),
        vec![
            "mx.skins.cursor.BusyCursor",
            "mx.skins.cursor.DragMove",
            "mx.skins.cursor.DragCopy",
            "mx.skins.cursor.DragReject",
            "mx.skins.cursor.DragLink",
        ]
    );
    assert_eq!(
        hashset_order_with_capacity(ids, 128),
        vec![
            "mx.skins.cursor.DragMove",
            "mx.skins.cursor.DragCopy",
            "mx.skins.cursor.DragLink",
            "mx.skins.cursor.BusyCursor",
            "mx.skins.cursor.DragReject",
        ]
    );
    let collision = vec!["Aa".to_string(), "BB".to_string()];
    assert_eq!(
        hashset_order_with_capacity(collision.clone(), 64),
        collision
    );
}

/// `DependencyWalker.dump` prints `<ext>` in the iteration order of
/// `LinkState.extdefs`, a JDK `HashSet` (`DependencyWalker.java:323-333`):
/// the bucket walk uses the whole external-def universe's table capacity,
/// not insertion or lexical order.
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

/// Seeding-chain rows (playerglobal 27.0 mods + fillers to the 743-def
/// universe, copy capacity 1024): colliding pairs resolve by the
/// mod-sorted seeding insertion — Timer (bucket 297) before Matrix,
/// Proxy before GraphicsGradientFill (bucket 580), Object before
/// LoaderContext (bucket 826).
#[test]
fn ext_java_order_resolves_colliding_pairs_by_seed_mods() {
    let mut seed: Vec<(i64, Vec<String>)> = vec![
        (1_508_976_237_609, vec!["flash.utils:Timer".to_string()]),
        (1_508_976_237_279, vec!["flash.geom:Matrix".to_string()]),
        (1_508_976_343_178, vec!["flash.utils:Proxy".to_string()]),
        (
            1_508_976_237_201,
            vec!["flash.display:GraphicsGradientFill".to_string()],
        ),
        (1_508_976_343_307, vec!["Object".to_string()]),
        (
            1_508_976_237_271,
            vec!["flash.system:LoaderContext".to_string()],
        ),
    ];
    for i in 0..737 {
        seed.push((1, vec![format!("filler:{i}")]));
    }
    let printed = vec![
        "flash.geom:Matrix".to_string(),
        "flash.utils:Timer".to_string(),
        "flash.display:GraphicsGradientFill".to_string(),
        "flash.utils:Proxy".to_string(),
        "Object".to_string(),
        "flash.system:LoaderContext".to_string(),
    ];
    assert_eq!(
        ext_java_order(&seed, &[], &printed),
        vec![
            "flash.utils:Timer".to_string(),
            "flash.geom:Matrix".to_string(),
            "flash.utils:Proxy".to_string(),
            "flash.display:GraphicsGradientFill".to_string(),
            "Object".to_string(),
            "flash.system:LoaderContext".to_string(),
        ]
    );
}
