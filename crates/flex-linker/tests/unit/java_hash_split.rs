//! Resize-split, fuzz and consumer-walk cases for the
//! `java_hash` treeification simulation (companion to
//! `java_hash_tree`): production vs the independent oracle in
//! `java_hash_oracle` over split/fuzz/walk shapes.

use flex_linker::{EmitNode, JavaHashSet, LinkUnit, java_bucket_emission_order};

use crate::java_hash_oracle::{OracleHashMap, bucket_of, colliders_at, fillers_avoiding};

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

fn colliders47() -> Vec<String> {
    let coll = colliders_at(64, 47, 16, "collider");
    assert_eq!(coll[0], "collider1004");
    assert_eq!(coll[1], "collider1026");
    coll
}

#[test]
fn resize_split_of_tree_bin_matches_oracle() {
    let coll = colliders47();
    let fill = fillers_avoiding(25, 64, 47, "filler");
    let grow = fillers_avoiding(30, 64, usize::MAX, "grower");
    // (a) 12-collider tree bin splits 8/8 at capacity 128
    // (both sides re-treeify); post-split inserts splice.
    let (mut set, mut oracle) = (JavaHashSet::new(), OracleHashMap::new());
    for f in &fill {
        put_both(&mut set, &mut oracle, f);
    }
    for c in &coll[..12] {
        put_both(&mut set, &mut oracle, c);
    }
    for g in &grow {
        put_both(&mut set, &mut oracle, g);
    }
    assert_same(&set, &oracle);
    let extra_lo: Vec<String> = colliders_at(128, 47, 30, "collider")
        .into_iter()
        .filter(|c| !coll.contains(c))
        .collect();
    let extra_hi: Vec<String> = colliders_at(128, 111, 30, "collider")
        .into_iter()
        .filter(|c| !coll.contains(c))
        .collect();
    for key in [&extra_lo[0], &extra_hi[0], &extra_lo[1], &extra_hi[1]] {
        put_both(&mut set, &mut oracle, key);
        assert_same(&set, &oracle);
    }
    // (b) asymmetric split: lo side (5) untreeifies at <= 6,
    // hi side (7) stays a tree; inserts land accordingly.
    let wide = colliders_at(64, 47, 40, "collider");
    let lo: Vec<String> = wide
        .iter()
        .filter(|c| bucket_of(c, 128) == 47)
        .take(5)
        .cloned()
        .collect();
    let hi: Vec<String> = wide
        .iter()
        .filter(|c| bucket_of(c, 128) == 111)
        .take(7)
        .cloned()
        .collect();
    let (mut set, mut oracle) = (JavaHashSet::new(), OracleHashMap::new());
    for f in &fill {
        put_both(&mut set, &mut oracle, f);
    }
    for c in lo.iter().chain(&hi) {
        put_both(&mut set, &mut oracle, c);
    }
    for g in &grow {
        put_both(&mut set, &mut oracle, g);
    }
    assert_same(&set, &oracle);
    for key in [&extra_lo[0], &extra_hi[0], &extra_lo[1], &extra_hi[1]] {
        if !lo.contains(key) && !hi.contains(key) {
            put_both(&mut set, &mut oracle, key);
            assert_same(&set, &oracle);
        }
    }
}

#[test]
fn deterministic_fuzz_matches_oracle() {
    let mut pool: Vec<String> = Vec::new();
    for (cap, bucket, count, prefix) in [
        (64usize, 47usize, 40usize, "collider"),
        (128, 47, 40, "collider"),
        (128, 111, 40, "collider"),
        (32, 5, 24, "collider"),
        (64, 11, 24, "eqmate"),
    ] {
        for name in colliders_at(cap, bucket, count, prefix) {
            if !pool.contains(&name) {
                pool.push(name);
            }
        }
    }
    for name in fillers_avoiding(60, 64, usize::MAX, "filler") {
        if !pool.contains(&name) {
            pool.push(name);
        }
    }
    for name in fillers_avoiding(40, 64, usize::MAX, "grower") {
        if !pool.contains(&name) {
            pool.push(name);
        }
    }
    // Deterministic LCG (no rand dependency in the test crate).
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize
    };
    for _round in 0..48 {
        let (mut set, mut oracle) = (JavaHashSet::new(), OracleHashMap::new());
        let mut present: Vec<String> = Vec::new();
        let nops = 60 + next() % 240;
        for _ in 0..nops {
            if !present.is_empty() && next() % 100 < 22 {
                let victim = present[next() % present.len()].clone();
                remove_both(&mut set, &mut oracle, &victim);
                present.retain(|k| k != &victim);
            } else {
                let key = pool[next() % pool.len()].clone();
                let is_new = !present.contains(&key);
                put_both(&mut set, &mut oracle, &key);
                if is_new {
                    present.push(key);
                }
            }
        }
        assert_same(&set, &oracle);
        for key in &present {
            assert!(set.contains(key), "contains {key}");
        }
    }
}

#[test]
fn bucket_walk_enqueues_treeified_deps_in_java_order() {
    // Consumer shape (`traverse` bucket mode): a root unit
    // whose dependency set treeifies (25 fillers + 9 colliders
    // in one bucket) enqueues the collider leaf units in the
    // recorded Java tree-bin order.
    let coll = colliders47();
    let fill = fillers_avoiding(25, 64, 47, "filler");
    let mut root_refs: Vec<String> = fill.clone();
    root_refs.extend(coll[..9].iter().cloned());
    let mut root = LinkUnit::new("Root.as", &["Root"], Vec::new(), false);
    root.references = root_refs.clone();
    root.dep_kinds = root_refs.iter().map(|_| "e".to_string()).collect();
    let mut units = vec![root];
    for c in &coll[..9] {
        units.push(LinkUnit::new(
            &format!("{c}.as"),
            &[c.as_str()],
            Vec::new(),
            false,
        ));
    }
    let seeds = vec!["Root".to_string()];
    let (_, app) = java_bucket_emission_order(&units, &[], &[], &seeds);
    let leaf_order: Vec<String> = app
        .iter()
        .filter_map(|node| match node {
            EmitNode::Unit(i) if *i > 0 => Some(coll[i - 1].clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        leaf_order,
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
}
