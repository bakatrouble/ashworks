//! Java `HashMap`/`HashSet` iteration-order simulation.
//!
//! `CatalogWriter` and `SwcDynamicArchive.save` iterate Java hash
//! collections, so a byte-faithful re-export must reproduce their
//! order. Java 8+ `HashMap` (the runtime the reference tools run
//! on) spreads the key hash as `h ^ (h >>> 16)`, indexes buckets
//! with `(capacity - 1) & hash`, appends new nodes at the bucket
//! tail, and splits buckets lo/hi on resize, preserving relative
//! order. `HashSet` is a `HashMap` with a dummy value, so the same
//! walk applies. Containers here are small (catalog components,
//! digests, deps, archive files), so bins stay below the
//! treeification threshold (8 entries at capacity >= 64,
//! `HashMap.java:259-265`); a treeified bin would iterate in
//! hash-then-key order instead of insertion order and is the one
//! documented divergence of this simulation.

/// `String.hashCode` over UTF-16 code units (`String.java:3735`):
/// `h = 31*h + unit`, 32-bit wrapping arithmetic.
#[must_use]
pub fn java_string_hash(s: &str) -> i32 {
    let mut h: i32 = 0;
    for unit in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(i32::from(unit));
    }
    h
}

/// The `HashMap` spread function (`hash(key)` in `HashMap.java`):
/// `h ^ (h >>> 16)` on the `String.hashCode` value (a null key
/// hashes to 0, which the dep-type map needs).
fn spread(hash: i32) -> u32 {
    let h = hash.cast_unsigned();
    h ^ (h >> 16)
}

/// Java `String.compareTo` order (lexicographic over UTF-16 code
/// units), for the `TreeSet<String>` definition sets the catalog
/// reader builds (`CatalogReader.java` `ScriptReader.clear`).
/// Differs from Rust byte order only for supplementary characters.
#[must_use]
pub fn java_string_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// Iteration order of a Java `HashMap` fed `keys` in insertion
/// order: returns the surviving positions (first insert of each
/// distinct key — a later `put` replaces the value but keeps the
/// node's bucket slot, `HashMap.java:327-342`) in bucket order.
/// `None` keys model the null key `HashMap` permits (dep types
/// read from a typeless `<dep>`).
#[must_use]
pub fn hashmap_order(keys: &[Option<&str>]) -> Vec<usize> {
    // Deduplicate to first-insert positions, mirroring put-replace.
    let mut unique: Vec<(u32, usize)> = Vec::new();
    for (i, key) in keys.iter().enumerate() {
        if unique.iter().any(|(_, pos)| keys[*pos] == *key) {
            continue;
        }
        let hash = key.map_or(0, java_string_hash);
        unique.push((spread(hash), i));
    }
    order_by_insertion(unique)
}

/// Same walk for the plain string-keyed collections (components,
/// libraries, digests, metadata, archive files).
#[must_use]
pub fn hashset_order(keys: &[&str]) -> Vec<usize> {
    let opts: Vec<Option<&str>> = keys.iter().map(|k| Some(*k)).collect();
    hashmap_order(&opts)
}

/// Enumeration order of the legacy `Hashtable` the flex zip
/// layer keeps its central-directory entries in
/// (`flex2.compiler.swc.zip.ZipFile.java:68,167,285`): keys are
/// `ZipEntry` objects hashing by name, initial capacity 11
/// (grow `2n+1` past the 0.75 threshold), chains prepend,
/// enumeration walks buckets high-to-low. The archive files
/// `HashMap` is then fed in this order, so a zip re-export
/// walks two hash stages.
#[must_use]
pub fn hashtable_enumeration(keys: &[&str]) -> Vec<usize> {
    let mut capacity: usize = 11;
    let mut threshold = capacity * 3 / 4;
    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); capacity];
    let mut count = 0usize;
    let bucket_of = |key: &str, cap: usize| -> usize {
        (java_string_hash(key).cast_unsigned() & 0x7fff_ffff) as usize % cap
    };
    for (pos, key) in keys.iter().enumerate() {
        // Hashtable.put replaces an equal key in place (chain
        // position kept); duplicate CEN names collapse likewise.
        if keys[..pos].contains(key) {
            continue;
        }
        if count >= threshold {
            let new_cap = capacity * 2 + 1;
            let mut grown: Vec<Vec<usize>> = vec![Vec::new(); new_cap];
            for bucket in buckets.iter().rev() {
                for p in bucket {
                    let idx = bucket_of(keys[*p], new_cap);
                    grown[idx].insert(0, *p);
                }
            }
            buckets = grown;
            capacity = new_cap;
            threshold = capacity * 3 / 4;
        }
        let idx = bucket_of(key, capacity);
        buckets[idx].insert(0, pos);
        count += 1;
    }
    let mut out = Vec::with_capacity(count);
    for bucket in buckets.iter().rev() {
        out.extend(bucket.iter().copied());
    }
    out
}

/// Bucket walk with Java growth: capacity starts at 16 on first
/// insert, threshold is 0.75 * capacity, resizing doubles and
/// splits each bucket into lo (`hash & oldCap == 0`, stays) and hi
/// (moves to `index + oldCap`) runs that keep their order
/// (`HashMap.resize`, `HashMap.java:696-746`).
fn order_by_insertion(nodes: Vec<(u32, usize)>) -> Vec<usize> {
    if nodes.is_empty() {
        return Vec::new();
    }
    let mut capacity: usize = 16;
    let mut buckets: Vec<Vec<(u32, usize)>> = vec![Vec::new(); capacity];
    let mut size = 0usize;
    for node in nodes {
        let idx = (node.0 as usize) & (capacity - 1);
        buckets[idx].push(node);
        size += 1;
        if size > capacity * 3 / 4 {
            let old_cap = capacity;
            capacity *= 2;
            let mut grown: Vec<Vec<(u32, usize)>> = vec![Vec::new(); capacity];
            for (i, bucket) in buckets.into_iter().enumerate() {
                for node in bucket {
                    let old_cap_u32 = u32::try_from(old_cap).unwrap_or(u32::MAX);
                    let target = if node.0 & old_cap_u32 == 0 {
                        i
                    } else {
                        i + old_cap
                    };
                    grown[target].push(node);
                }
            }
            buckets = grown;
        }
    }
    buckets.into_iter().flatten().map(|(_, pos)| pos).collect()
}
