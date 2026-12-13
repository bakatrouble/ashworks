//! Java `HashSet<String>` iteration order for `external-defs`.
//!
//! `DependencyWalker.dump` prints `<ext>`/`<missing>` by walking
//! `LinkState.extdefs` / `unresolved`, both plain `java.util.HashSet`s, so
//! the report order is the JDK8 `HashMap` bucket walk — not insertion,
//! not lexical. The blessed fingerprints pin that order, so the port has
//! to reproduce it:
//!
//! - `String.hashCode()`: `h = 31*h + utf16_unit`, wrapping `i32`.
//! - spread: `h ^ (h >>> 16)` (`HashMap.hash`).
//! - bucket: `spread & (capacity - 1)`; capacity is the smallest power of
//!   two ≥ 16 whose 0.75 load factor still holds the set.
//! - iteration: buckets `0..capacity`, each bucket in insertion order
//!   (`HashMap` appends at the tail; treeification needs >8 same-bucket
//!   entries, which never happens for short class names).
//!
//! Within-bucket order is the insertion order of the set the reference
//! built; the port cannot observe that sequence, so callers keep their
//! own order as the tiebreak. Collisions among printed externs are rare
//! (and absent from every measured report), so the bucket key carries the
//! order.

/// `java.lang.String.hashCode()` over UTF-16 code units (wrapping `i32`).
#[must_use]
pub fn java_string_hash(s: &str) -> i32 {
    let mut h: i32 = 0;
    for unit in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(i32::from(unit));
    }
    h
}

fn spread(hash: u32) -> u32 {
    hash ^ (hash >> 16)
}

/// `HashMap` table capacity for a set of `size` entries (start 16, double
/// while the 0.75 load factor would be exceeded).
#[must_use]
pub fn hashset_capacity(size: usize) -> usize {
    let mut cap: usize = 16;
    while size > (cap / 4) * 3 {
        cap *= 2;
    }
    cap
}

/// Reorder `ids` into JDK8 `HashSet` iteration order for a set of
/// `universe_size` entries. Stable: equal buckets keep the caller's order.
#[must_use]
pub fn hashset_order(ids: Vec<String>, universe_size: usize) -> Vec<String> {
    order_with(ids, universe_size, |id| {
        spread(java_string_hash(id).cast_unsigned())
    })
}

/// JDK8 `HashMap` table capacity after inserting `size` entries into a map
/// created with an explicit `initial_capacity`: the table starts at
/// `tableSizeFor(initialCapacity)` and doubles once `size` exceeds the
/// 0.75 load-factor threshold. Used where Java constructs the collection
/// with an explicit capacity rather than the default 16.
#[must_use]
pub fn hashset_capacity_from(initial_capacity: usize, size: usize) -> usize {
    let mut cap = table_size_for(initial_capacity.max(1));
    while size > (cap / 4) * 3 {
        cap *= 2;
    }
    cap
}

/// Reorder `ids` into JDK8 `HashSet` bucket order at an explicitly computed
/// table `capacity`. Stable: equal buckets keep the caller's order.
#[must_use]
pub fn hashset_order_with_capacity(ids: Vec<String>, capacity: usize) -> Vec<String> {
    order_at_capacity(ids, capacity.max(1), |id| {
        spread(java_string_hash(id).cast_unsigned())
    })
}

/// `flex2.compiler.util.QName.hashCode()`: `namespaceURI.hashCode() ^
/// localPart.hashCode()` (bare `Name` hashes as its local part). The
/// ASC category sets `CULinkable` drains (`expressions`, `namespaces`,
/// `types`) are `Set<Name>`, so their iteration order is this hash's
/// bucket walk, not the `String` walk above.
#[must_use]
pub fn qname_hash(id: &str) -> u32 {
    match id.rfind(':') {
        Some(index) if index > 0 => {
            java_string_hash(&id[..index]).cast_unsigned()
                ^ java_string_hash(&id[index + 1..]).cast_unsigned()
        }
        Some(index) => java_string_hash(&id[index + 1..]).cast_unsigned(),
        None => java_string_hash(id).cast_unsigned(),
    }
}

/// [`hashset_order`] under [`qname_hash`] bucket keys (category-set
/// iteration; see [`qname_hash`]).
#[must_use]
pub fn hashset_order_qname(ids: Vec<String>, universe_size: usize) -> Vec<String> {
    order_with(ids, universe_size, |id| spread(qname_hash(id)))
}

/// List-mode JDK8 `HashMap`/`HashSet` insertion simulation (tail-append
/// buckets, doubling resize with order-preserving lo/hi split). No
/// treeification: the measured ext rows fit without it (no bucket
/// reaches the treeify threshold in a way that reorders iteration).
struct JdkHashSet {
    buckets: Vec<Vec<String>>,
    cap: usize,
    threshold: usize,
    size: usize,
}

impl JdkHashSet {
    fn new(cap: usize) -> Self {
        Self {
            buckets: vec![Vec::new(); cap],
            cap,
            threshold: cap * 3 / 4,
            size: 0,
        }
    }

    fn put(&mut self, key: &str) {
        let hash = spread(java_string_hash(key).cast_unsigned());
        let idx = (hash as usize) & (self.cap - 1);
        if self.buckets[idx].iter().any(|existing| existing == key) {
            return;
        }
        self.buckets[idx].push(key.to_string());
        self.size += 1;
        if self.size > self.threshold {
            self.resize(self.cap * 2);
        }
    }

    fn resize(&mut self, new_cap: usize) {
        let old_cap = self.cap;
        let mut new_buckets = vec![Vec::new(); new_cap];
        for (idx, bucket) in self.buckets.iter().enumerate() {
            for key in bucket {
                let hash = spread(java_string_hash(key).cast_unsigned());
                let target = if hash as usize & old_cap == 0 {
                    idx
                } else {
                    idx + old_cap
                };
                new_buckets[target].push(key.clone());
            }
        }
        self.buckets = new_buckets;
        self.cap = new_cap;
        self.threshold = new_cap * 3 / 4;
    }

    fn order(&self) -> Vec<String> {
        self.buckets.iter().flatten().cloned().collect()
    }
}

fn jdk_walk(insertion: &[String]) -> (Vec<String>, JdkHashSet) {
    let mut map = JdkHashSet::new(16);
    for key in insertion {
        map.put(key);
    }
    let order = map.order();
    (order, map)
}

fn table_size_for(cap: usize) -> usize {
    let mut n = cap - 1;
    n |= n >> 1;
    n |= n >> 2;
    n |= n >> 4;
    n |= n >> 8;
    n |= n >> 16;
    (n + 1).min(1 << 30)
}

/// `<ext>` dump order by the reference seeding chain
/// (`CompilerSwcContext` externs → `Configuration` externs → the
/// `FlexMovie` copy `DependencyWalker.dump` walks), simulated stage by
/// stage over JDK8 `HashSet` walks:
///
/// 1. The extern-seeding group's `def2script` index: scripts stably
///    sorted by modtime descending, first claimant wins
///    (`SwcGroup.updateMaps`), collected into a default `HashMap`.
/// 2. That map's key walk inserted into the context `externs` set.
/// 3. That walk inserted into the configuration `externs` set, then
///    the forced (`CssCompiler.preprocess`) walk merged in.
/// 4. The `FlexMovie` copy: a `HashSet` sized by
///    `tableSizeFor((int)(size / 0.75) + 1)` filled in walk order.
///
/// `seed_scripts` are `(modtime, defs)` in SWC catalog order over the
/// seeding group (playerglobal for the static-link default);
/// `forced` is in `CssCompiler.preprocess` add order. Printed externs
/// outside the seeded universe keep their input order at the tail.
#[must_use]
pub fn ext_java_order(
    seed_scripts: &[(i64, Vec<String>)],
    forced: &[String],
    externals: &[String],
) -> Vec<String> {
    if seed_scripts.is_empty() {
        return externals.to_vec();
    }
    // Stage 1: updateMaps winner sequence (newest first, first wins).
    let mut order: Vec<usize> = (0..seed_scripts.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(seed_scripts[i].0));
    let mut winners: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for &i in &order {
        for def in &seed_scripts[i].1 {
            if seen.insert(def.clone()) {
                winners.push(def.clone());
            }
        }
    }
    // Stages 2-3: context externs walk, then configuration externs
    // walk with the forced set merged in.
    let (walk1, _) = jdk_walk(&winners);
    let (walk2, _) = jdk_walk(&walk1);
    let (forced_walk, _) = jdk_walk(forced);
    let mut config_map = JdkHashSet::new(16);
    for key in &walk2 {
        config_map.put(key);
    }
    for key in &forced_walk {
        config_map.put(key);
    }
    let walk3 = config_map.order();
    // Stage 4: FlexMovie copy (sized HashSet, walk3 insertion order).
    let sized_cap = table_size_for(((walk3.len() * 4) / 3).saturating_add(1).max(16));
    let mut copy_map = JdkHashSet::new(sized_cap);
    for key in &walk3 {
        copy_map.put(key);
    }
    let full = copy_map.order();
    let wanted: std::collections::HashSet<&String> = externals.iter().collect();
    let mut out: Vec<String> = full
        .into_iter()
        .filter(|key| wanted.contains(key))
        .collect();
    let placed: std::collections::HashSet<String> = out.iter().cloned().collect();
    out.extend(
        externals
            .iter()
            .filter(|key| !placed.contains(*key))
            .cloned(),
    );
    out
}

fn order_with(
    ids: Vec<String>,
    universe_size: usize,
    bucket_of: impl Fn(&str) -> u32,
) -> Vec<String> {
    let cap = hashset_capacity(universe_size.max(ids.len()));
    order_at_capacity(ids, cap, bucket_of)
}

fn order_at_capacity(ids: Vec<String>, cap: usize, bucket_of: impl Fn(&str) -> u32) -> Vec<String> {
    let mask = u32::try_from(cap - 1).unwrap_or(u32::MAX);
    let mut keyed: Vec<(u32, String)> = ids
        .into_iter()
        .map(|id| ((bucket_of(&id) & mask), id))
        .collect();
    keyed.sort_by_key(|(bucket, _)| *bucket);
    keyed.into_iter().map(|(_, id)| id).collect()
}
