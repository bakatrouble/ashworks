//! Java 8 bin treeification in the `java_hash` simulation
//! (FLEX-32): bins treeify on the 9th insertion into an
//! 8-node bin (cap >= 64; below that `treeifyBin` resizes),
//! iterate in linked order with root splices — not sorted
//! hash order — untreeify on removal (structural test) and
//! on resize split (`<= 6`), and split tree bins lo/hi.
//! Expected orders are computed by the independent oracle in
//! `java_hash_oracle` and cross-checked against segments
//! recorded from real JVMs (Java 8 and 17 agree).

use flex_linker::JavaHashSet;

use crate::java_hash_oracle::{
    OracleHashMap, bucket_of, colliders_at, fillers_avoiding, segment, spread_hash,
};

fn assert_same(set: &JavaHashSet, oracle: &OracleHashMap) {
    assert_eq!(set.iteration_order(), oracle.order());
    assert_eq!(set.len(), oracle.len());
}

fn put_both(set: &mut JavaHashSet, oracle: &mut OracleHashMap, key: &str) {
    assert_eq!(set.insert(key), oracle.put(key), "insert {key}");
}

fn remove_both(set: &mut JavaHashSet, oracle: &mut OracleHashMap, key: &str) {
    assert_eq!(set.remove(key), oracle.remove(key), "remove {key}");
}

/// The collider family in bucket 47 at capacity 64 used by the
/// recorded segments below (found by scanning `collider{i}`).
fn colliders47() -> Vec<String> {
    let coll = colliders_at(64, 47, 16, "collider");
    assert_eq!(coll[0], "collider1004");
    assert_eq!(coll[1], "collider1026");
    coll
}

#[test]
fn crossing_7_8_9_entries_matches_recorded_java_order() {
    let coll = colliders47();
    let fill = fillers_avoiding(25, 64, 47, "filler");
    let (mut set, mut oracle) = (JavaHashSet::new(), OracleHashMap::new());
    for f in &fill {
        put_both(&mut set, &mut oracle, f);
    }
    // 7 entries: plain chain, insertion order.
    for c in &coll[..7] {
        put_both(&mut set, &mut oracle, c);
    }
    assert_same(&set, &oracle);
    assert_eq!(segment(&set.iteration_order(), &coll[..7]), coll[..7]);
    // 8 entries: still a plain chain (`treeifyBin` fires on the
    // NEXT insertion into the 8-node bin).
    put_both(&mut set, &mut oracle, &coll[7]);
    assert_same(&set, &oracle);
    assert_eq!(segment(&set.iteration_order(), &coll[..8]), coll[..8]);
    // 9 entries: treeified. Recorded Java order: the RB root
    // (collider1147) spliced to the front, chain order kept.
    put_both(&mut set, &mut oracle, &coll[8]);
    assert_same(&set, &oracle);
    assert_eq!(
        segment(&set.iteration_order(), &coll[..9]),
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
    // 12 entries: further `putTreeVal` splices/root moves,
    // still not sorted-by-hash order.
    for c in &coll[9..12] {
        put_both(&mut set, &mut oracle, c);
    }
    assert_same(&set, &oracle);
    assert_eq!(
        segment(&set.iteration_order(), &coll[..12]),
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
}

#[test]
fn removal_untreeifies_then_reinsertion_retreeifies() {
    let coll = colliders47();
    let fill = fillers_avoiding(25, 64, 47, "filler");
    let (mut set, mut oracle) = (JavaHashSet::new(), OracleHashMap::new());
    for f in &fill {
        put_both(&mut set, &mut oracle, f);
    }
    for c in &coll[..9] {
        put_both(&mut set, &mut oracle, c);
    }
    assert_same(&set, &oracle);
    // Remove down to 6 in the bin: still a tree (structural
    // test not yet met); linked order is unlink + root moves.
    for c in &coll[..3] {
        remove_both(&mut set, &mut oracle, c);
        assert_same(&set, &oracle);
    }
    assert_eq!(
        segment(&set.iteration_order(), &coll[..9]),
        [
            "collider1147",
            "collider1103",
            "collider1125",
            "collider1169",
            "collider1202",
            "collider1224"
        ]
    );
    // Fourth removal (bin 6 -> 5) meets the structural
    // untreeify test: the bin becomes a plain chain.
    remove_both(&mut set, &mut oracle, &coll[3]);
    assert_same(&set, &oracle);
    assert_eq!(
        segment(&set.iteration_order(), &coll[..9]),
        [
            "collider1147",
            "collider1125",
            "collider1169",
            "collider1202",
            "collider1224"
        ]
    );
    // Plain-bin inserts append at the tail.
    for c in &coll[9..12] {
        put_both(&mut set, &mut oracle, c);
        assert_same(&set, &oracle);
    }
    assert_eq!(
        segment(&set.iteration_order(), &coll[..12]),
        [
            "collider1147",
            "collider1125",
            "collider1169",
            "collider1202",
            "collider1224",
            "collider1246",
            "collider1268",
            "collider1301"
        ]
    );
    // The 9th entry of the bin re-treeifies it (root
    // collider1224 spliced to the front).
    remove_both(&mut set, &mut oracle, &coll[0]);
    put_both(&mut set, &mut oracle, &coll[12]);
    assert_same(&set, &oracle);
    assert_eq!(
        segment(&set.iteration_order(), &coll[..13]),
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
    assert!(!set.remove("collider1004"));
    assert!(!set.insert("collider1147"));
    assert!(set.contains("collider1147"));
    assert!(!set.contains("collider1004"));
}

#[test]
fn small_table_treeify_bin_resizes_instead_of_treeifying() {
    // Ten keys sharing bucket 5 at capacity 32 (so bucket 5 at
    // capacity 16 too): the 9th insertion calls `treeifyBin`
    // at capacity 16 < 64, which resizes 16 -> 32 and splits
    // the bin into buckets 5 and 21 (recorded Java order).
    let coll = colliders_at(32, 5, 12, "collider");
    assert_eq!(coll[0], "collider12");
    let (mut set, mut oracle) = (JavaHashSet::new(), OracleHashMap::new());
    for c in &coll[..10] {
        put_both(&mut set, &mut oracle, c);
    }
    assert_same(&set, &oracle);
    assert_eq!(
        set.iteration_order(),
        [
            "collider12",
            "collider34",
            "collider56",
            "collider78",
            "collider161",
            "collider23",
            "collider45",
            "collider67",
            "collider89",
            "collider150"
        ]
    );
}

#[test]
fn equal_full_hash_keys_order_by_compare_to() {
    // `Aa`/`BB` blocks share `String.hashCode`, so all eight
    // strings share the full spread hash; tree descent ties
    // break by `String.compareTo`.
    let eq: Vec<String> = [
        "AaAaAa7", "AaAaBB7", "AaBBAa7", "AaBBBB7", "BBAaAa7", "BBAaBB7", "BBBBAa7", "BBBBBB7",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    assert!(eq.iter().all(|s| spread_hash(s) == spread_hash(&eq[0])));
    let bucket = bucket_of(&eq[0], 64);
    assert_eq!(bucket, 11);
    let fill = fillers_avoiding(25, 64, bucket, "filler");
    let mates = colliders_at(64, bucket, 6, "eqmate");
    assert_eq!(mates[0], "eqmate31");
    let (mut set, mut oracle) = (JavaHashSet::new(), OracleHashMap::new());
    for f in &fill {
        put_both(&mut set, &mut oracle, f);
    }
    for s in &eq {
        put_both(&mut set, &mut oracle, s);
    }
    for m in &mates {
        put_both(&mut set, &mut oracle, m);
    }
    assert_same(&set, &oracle);
    let mut keys = eq.clone();
    keys.extend(mates.iter().cloned());
    assert_eq!(
        segment(&set.iteration_order(), &keys),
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
