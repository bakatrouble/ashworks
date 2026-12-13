//! JDK `ConcurrentHashMap` iteration order (backing `java.util.Properties`
//! key order in modern JDKs): pow2 table from 16, `spread(hash) & (cap-1)`
//! buckets walked ascending, resize after the insert that reaches the
//! threshold. Transfer keeps each bin's final lo/hi class-run intact and
//! prepends the prefix nodes (reversing them).

/// JDK `ConcurrentHashMap` iteration order over `keys` in insertion
/// order (duplicates must be pre-deduped by the caller): pow2 table
/// from 16, `spread(hash) & (cap-1)` buckets walked ascending, resize
/// after the insert that reaches the threshold. Transfer keeps each
/// bin's final lo/hi class-run intact and prepends the prefix nodes
/// (reversing them) — the discipline modern `Properties` key order
/// exhibits (measured against JDK 27 output for the SDK bundles).
pub(super) fn chm_iteration_order(keys: &[String]) -> Vec<usize> {
    fn spread(key: &str) -> u32 {
        let h = flex_media::java_string_hash(key).cast_unsigned();
        h ^ (h >> 16)
    }
    fn resize(table: Vec<Vec<usize>>, cap: usize, keys: &[String]) -> Vec<Vec<usize>> {
        let mut next: Vec<Vec<usize>> = vec![Vec::new(); cap * 2];
        for bucket in table {
            if bucket.is_empty() {
                continue;
            }
            let mut last_idx = 0usize;
            let mut last_class = spread(&keys[bucket[0]]) as usize & cap;
            for (j, &idx) in bucket.iter().enumerate().skip(1) {
                let class = spread(&keys[idx]) as usize & cap;
                if class != last_class {
                    last_class = class;
                    last_idx = j;
                }
            }
            let mut lo: Vec<usize> = if last_class == 0 {
                bucket[last_idx..].to_vec()
            } else {
                Vec::new()
            };
            let mut hi: Vec<usize> = if last_class != 0 {
                bucket[last_idx..].to_vec()
            } else {
                Vec::new()
            };
            for &idx in &bucket[..last_idx] {
                if spread(&keys[idx]) as usize & cap == 0 {
                    lo.insert(0, idx);
                } else {
                    hi.insert(0, idx);
                }
            }
            if !lo.is_empty() {
                let target = spread(&keys[lo[0]]) as usize & (cap * 2 - 1);
                next[target] = lo;
            }
            if !hi.is_empty() {
                let target = spread(&keys[hi[0]]) as usize & (cap * 2 - 1);
                next[target] = hi;
            }
        }
        next
    }
    let mut cap = 16usize;
    let mut thresh = cap * 3 / 4;
    let mut table: Vec<Vec<usize>> = vec![Vec::new(); cap];
    let mut count = 0usize;
    for (i, key) in keys.iter().enumerate() {
        table[spread(key) as usize & (cap - 1)].push(i);
        count += 1;
        if count >= thresh {
            table = resize(std::mem::take(&mut table), cap, keys);
            cap *= 2;
            thresh = cap * 3 / 4;
        }
    }
    table.into_iter().flatten().collect()
}
