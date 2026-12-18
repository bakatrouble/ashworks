//! Java 8 bin treeification in the `swcdepends` `JavaHashMap`
//! simulation (FLEX-32 follow-up): treeify on the 9th insertion
//! into an 8-node bin at capacity >= 64 (resize instead below),
//! linked-order tree iteration with root splices, structural
//! untreeify on removal, <= 6 untreeify on resize split.
//! Expected orders are recorded from live JVM `HashMap` runs
//! (Java 8 and 17 agree), including `with_capacity` shapes.

use flex_sdk_cli::swcdepends::javahash::{JavaHashMap, java_string_hash};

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

fn segment(order: &[String], keys: &[String]) -> Vec<String> {
    order.iter().filter(|k| keys.contains(k)).cloned().collect()
}

fn put_all(map: &mut JavaHashMap, keys: &[String]) {
    for k in keys {
        assert!(map.put(k));
    }
}

fn colliders47() -> Vec<String> {
    let coll = colliders(64, 47, 16, "collider");
    assert_eq!(coll[0], "collider1004");
    assert_eq!(coll[1], "collider1026");
    coll
}

#[test]
fn default_capacity_crossing_7_8_9_matches_recorded_java() {
    let coll = colliders47();
    let fill = fillers(25, 64, 47, "filler");
    let mut map = JavaHashMap::new();
    put_all(&mut map, &fill);
    put_all(&mut map, &coll[..7]);
    assert_eq!(segment(&map.iteration_order(), &coll[..7]), coll[..7]);
    assert!(map.put(&coll[7]));
    assert_eq!(segment(&map.iteration_order(), &coll[..8]), coll[..8]);
    assert!(map.put(&coll[8]));
    assert_eq!(
        segment(&map.iteration_order(), &coll[..9]),
        &[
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
    put_all(&mut map, &coll[9..12]);
    assert_eq!(
        segment(&map.iteration_order(), &coll[..12]),
        &[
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
    // Duplicate put into the tree bin keeps its slot.
    assert!(!map.put(&coll[0]));
    assert!(map.contains(&coll[0]));
    assert_eq!(map.len(), 25 + 12);
}

#[test]
fn with_capacity_64_treeifies_without_growth_and_removal_untreeifies() {
    let coll = colliders47();
    let fill = fillers(25, 64, 47, "filler");
    let mut map = JavaHashMap::with_capacity(64);
    for f in &fill {
        map.put(f);
    }
    for c in &coll[..9] {
        map.put(c);
    }
    assert_eq!(
        segment(&map.iteration_order(), &coll[..9]),
        &[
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
    // Removals drain the tree; the 4th (bin 6 -> 5) meets the
    // structural untreeify test, after which inserts append.
    let stages: [&[&str]; 4] = [
        &[
            "collider1147",
            "collider1026",
            "collider1048",
            "collider1103",
            "collider1125",
            "collider1169",
            "collider1202",
            "collider1224",
        ],
        &[
            "collider1147",
            "collider1048",
            "collider1103",
            "collider1125",
            "collider1169",
            "collider1202",
            "collider1224",
        ],
        &[
            "collider1147",
            "collider1103",
            "collider1125",
            "collider1169",
            "collider1202",
            "collider1224",
        ],
        &[
            "collider1147",
            "collider1125",
            "collider1169",
            "collider1202",
            "collider1224",
        ],
    ];
    for (step, expected) in stages.iter().enumerate() {
        assert!(map.remove(&coll[step]));
        assert_eq!(segment(&map.iteration_order(), &coll[..12]), *expected);
    }
    assert!(map.put(&coll[9]));
    assert_eq!(
        segment(&map.iteration_order(), &coll[..12]),
        &[
            "collider1147",
            "collider1125",
            "collider1169",
            "collider1202",
            "collider1224",
            "collider1246"
        ]
    );
    assert!(!map.remove(&coll[0]));
    assert!(map.contains(&coll[9]));
}

#[test]
fn with_capacity_5_small_table_treeify_bin_resizes() {
    // `HashMap(5)` allocates cap 8; ten keys in bucket 3 at
    // cap 8 hit `treeifyBin` on the 9th insertion, which at
    // cap 8 < 64 resizes (recorded Java order).
    let coll = colliders(8, 3, 12, "collider");
    assert_eq!(coll[0], "collider3");
    let mut map = JavaHashMap::with_capacity(5);
    for c in &coll[..10] {
        map.put(c);
    }
    assert_eq!(
        map.iteration_order(),
        [
            "collider3",
            "collider10",
            "collider21",
            "collider32",
            "collider43",
            "collider54",
            "collider65",
            "collider76",
            "collider18",
            "collider29"
        ]
    );
}

#[test]
fn with_capacity_0_allocates_one_and_grows() {
    // `HashMap(0)`: tableSizeFor(0) = 1, threshold 0; the
    // first inserts cascade resizes 1 -> 2 -> 4 -> 8.
    let mut map = JavaHashMap::with_capacity(0);
    for k in ["a", "b", "c", "d", "e", "f", "g", "h"] {
        assert!(map.put(k));
    }
    assert_eq!(
        map.iteration_order(),
        ["a", "b", "c", "d", "e", "f", "g", "h"]
    );
}

#[test]
fn default_removal_drain_then_retreeify_matches_recorded_java() {
    let coll = colliders47();
    let fill = fillers(25, 64, 47, "filler");
    let mut map = JavaHashMap::new();
    for f in &fill {
        map.put(f);
    }
    for c in &coll[..9] {
        map.put(c);
    }
    for c in &coll[..4] {
        assert!(map.remove(c));
    }
    for c in &coll[9..13] {
        assert!(map.put(c));
    }
    assert_eq!(
        segment(&map.iteration_order(), &coll[..13]),
        [
            "collider1224",
            "collider1147",
            "collider1125",
            "collider1169",
            "collider1202",
            "collider1246",
            "collider1268",
            "collider1301",
            "collider1323"
        ]
    );
}
