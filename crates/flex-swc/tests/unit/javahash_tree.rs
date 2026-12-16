//! Java 8 bin treeification in the `flex-swc` hash-order
//! simulation (FLEX-32 follow-up): insert-only walks now
//! treeify on the 9th insertion into an 8-node bin at
//! capacity >= 64 (resize instead below 64), iterate tree
//! bins in linked order with root splices, and untreeify
//! resize-split sides at <= 6. Expected orders/positions are
//! recorded from live JVM `HashMap`/`HashSet` runs (Java 8
//! and 17 agree); inputs mirror the `flex-linker` segments.

use flex_swc::write::javahash::{hashmap_order, hashset_order, java_string_hash};

fn bucket_of(key: &str, cap: usize) -> usize {
    let h = java_string_hash(key).cast_unsigned();
    ((h ^ (h >> 16)) as usize) & (cap - 1)
}

fn colliders(cap: usize, bucket: usize, count: usize, prefix: &str) -> Vec<String> {
    let mut out = Vec::with_capacity(count);
    let mut i = 0usize;
    while out.len() < count {
        let name = format!("{prefix}{i}");
        i += 1;
        if bucket_of(&name, cap) == bucket {
            out.push(name);
        }
    }
    out
}

fn fillers(n: usize, cap: usize, bucket: usize, prefix: &str) -> Vec<String> {
    let mut out = Vec::with_capacity(n);
    let mut i = 0usize;
    while out.len() < n {
        let name = format!("{prefix}{i}");
        i += 1;
        if bucket_of(&name, cap) != bucket {
            out.push(name);
        }
    }
    out
}

/// `hashset_order` mapped back to key order.
fn ordered(keys: &[String]) -> Vec<String> {
    let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    hashset_order(&refs)
        .iter()
        .map(|&p| keys[p].clone())
        .collect()
}

fn segment(order: &[String], keys: &[String]) -> Vec<String> {
    order.iter().filter(|k| keys.contains(k)).cloned().collect()
}

fn colliders47() -> Vec<String> {
    let coll = colliders(64, 47, 16, "collider");
    assert_eq!(coll[0], "collider1004");
    assert_eq!(coll[1], "collider1026");
    coll
}

#[test]
fn crossing_7_8_9_positions_match_recorded_java() {
    let coll = colliders47();
    let fill = fillers(25, 64, 47, "filler");
    let stage = |n: usize| -> Vec<String> {
        let mut keys = fill.clone();
        keys.extend(coll[..n].iter().cloned());
        keys
    };
    // 7 and 8 entries: plain chain (insertion order); the
    // treeify trigger is the 9th insertion.
    assert_eq!(segment(&ordered(&stage(7)), &coll[..7]), coll[..7]);
    assert_eq!(segment(&ordered(&stage(8)), &coll[..8]), coll[..8]);
    // 9 entries: treeified — root collider1147 spliced front.
    assert_eq!(
        segment(&ordered(&stage(9)), &coll[..9]),
        [
            "collider1147",
            "collider1004",
            "collider1026",
            "collider1048",
            "collider1103",
            "collider1125",
            "collider1169",
            "collider1202",
            "collider1224"
        ]
    );
    // 12 entries: putTreeVal splices/root moves (not sorted).
    assert_eq!(
        segment(&ordered(&stage(12)), &coll[..12]),
        [
            "collider1147",
            "collider1004",
            "collider1301",
            "collider1026",
            "collider1048",
            "collider1103",
            "collider1125",
            "collider1169",
            "collider1202",
            "collider1224",
            "collider1268",
            "collider1246"
        ]
    );
    // Positions are a permutation of the input indices.
    let keys = stage(12);
    let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    let mut positions = hashset_order(&refs);
    positions.sort_unstable();
    assert_eq!(positions, (0..keys.len()).collect::<Vec<_>>());
}

#[test]
fn small_table_treeify_bin_resizes_instead_of_treeifying() {
    // Ten keys in bucket 5 at cap 32 (bucket 5 at cap 16 too):
    // the 9th insertion triggers `treeifyBin` at cap 16 < 64,
    // which resizes to 32 and splits the bin (recorded Java
    // positions over the input list).
    let coll = colliders(32, 5, 12, "collider");
    assert_eq!(coll[0], "collider12");
    let keys: Vec<&str> = coll[..10].iter().map(String::as_str).collect();
    assert_eq!(hashset_order(&keys), [0, 2, 4, 6, 9, 1, 3, 5, 7, 8]);
}

#[test]
fn equal_full_hash_keys_order_by_compare_to() {
    let eq: Vec<String> = [
        "AaAaAa7", "AaAaBB7", "AaBBAa7", "AaBBBB7", "BBAaAa7", "BBAaBB7", "BBBBAa7", "BBBBBB7",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    let bucket = bucket_of(&eq[0], 64);
    assert_eq!(bucket, 11);
    let fill = fillers(25, 64, bucket, "filler");
    let mates = colliders(64, bucket, 6, "eqmate");
    assert_eq!(mates[0], "eqmate31");
    let mut keys = fill;
    keys.extend(eq.iter().cloned());
    keys.extend(mates.iter().cloned());
    let mut seg_keys = eq.clone();
    seg_keys.extend(mates.iter().cloned());
    assert_eq!(
        segment(&ordered(&keys), &seg_keys),
        [
            "AaBBBB7",
            "AaAaAa7",
            "AaAaBB7",
            "AaBBAa7",
            "BBAaAa7",
            "BBAaBB7",
            "BBBBAa7",
            "BBBBBB7",
            "eqmate31",
            "eqmate53",
            "eqmate119",
            "eqmate218",
            "eqmate75",
            "eqmate97"
        ]
    );
}

#[test]
fn resize_split_of_tree_bin_matches_recorded_java() {
    // 12-collider tree bin at cap 64 splits 6/6 at cap 128
    // (both sides <= UNTREEIFY_THRESHOLD after the split's
    // lo/hi partition of the 12 in linked order: recorded
    // collider order below). Growers push size past 48.
    let coll = colliders47();
    let fill = fillers(25, 64, 47, "filler");
    let grow = fillers(30, 64, usize::MAX, "grower");
    let mut keys = fill;
    keys.extend(coll[..12].iter().cloned());
    keys.extend(grow);
    assert_eq!(
        segment(&ordered(&keys), &coll[..12]),
        [
            "collider1147",
            "collider1301",
            "collider1026",
            "collider1103",
            "collider1224",
            "collider1268",
            "collider1004",
            "collider1048",
            "collider1125",
            "collider1169",
            "collider1202",
            "collider1246"
        ]
    );
}

#[test]
fn null_key_and_duplicate_put_keep_recorded_positions() {
    // Null key hashes to bucket 0; single null survives dedup.
    assert_eq!(
        hashmap_order(&[Some("a"), None, Some("b"), Some("c")]),
        [1, 0, 2, 3]
    );
    // Duplicate put keeps the first-insert slot/position: the
    // 9-collider walk with collider1004 re-put at the end
    // yields the recorded 9-entry positions unchanged.
    let coll = colliders47();
    let fill = fillers(25, 64, 47, "filler");
    let mut keys: Vec<Option<&str>> = fill
        .iter()
        .chain(coll[..9].iter())
        .map(|s| Some(s.as_str()))
        .collect();
    keys.push(Some(&coll[0]));
    assert_eq!(
        hashmap_order(&keys),
        [
            14, 13, 12, 11, 9, 18, 8, 17, 16, 15, 5, 4, 7, 6, 19, 1, 0, 3, 2, 10, 24, 23, 22, 30,
            25, 26, 27, 28, 29, 31, 32, 33, 21, 20
        ]
    );
}
