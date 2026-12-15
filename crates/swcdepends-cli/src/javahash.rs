//! Java 8+ `HashMap`/`HashSet` iteration-order simulation for
//! the string-keyed collections `SwcDependencyUtil` walks
//! (`swcDefMap`, `swcExternMap`, dependency sets, predecessor
//! sets). Spread hash `h ^ (h >>> 16)`, bucket index
//! `(capacity - 1) & hash`, tail-append within a bucket, and
//! lo/hi split on resize (`HashMap.java`).
//!
//! Documented divergence: bins that treeify in Java (>= 8
//! entries at capacity >= 64) iterate in hash order there;
//! this simulation keeps insertion order inside every bin.
//! Such bins need eight spread-hash collisions in one bucket,
//! which the dependency maps do not reach on realistic inputs.

/// `String.hashCode` over UTF-16 code units, wrapping i32.
#[must_use]
pub fn java_string_hash(s: &str) -> i32 {
    let mut h: i32 = 0;
    for unit in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(i32::from(unit));
    }
    h
}

/// `String.compareTo` order (UTF-16 code-unit lexicographic).
#[must_use]
pub fn java_string_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn spread(hash: i32) -> u32 {
    let h = hash.cast_unsigned();
    h ^ (h >> 16)
}

/// `HashMap.tableSizeFor`: smallest power of two >= `cap`
/// (minimum 1; `HashMap(0)` allocates 1 on first use in the
/// reference, `HashMap(5)` allocates 8).
fn table_size_for(cap: usize) -> usize {
    let mut n = cap.saturating_sub(1);
    n |= n >> 1;
    n |= n >> 2;
    n |= n >> 4;
    n |= n >> 8;
    n |= n >> 16;
    n.saturating_add(1)
}

/// A Java `HashMap<String, _>` reduced to its key order:
/// buckets of `(spread_hash, key)` in insertion order.
#[derive(Debug, Clone)]
pub struct JavaHashMap {
    capacity: usize,
    threshold: usize,
    initial_capacity: usize,
    buckets: Vec<Vec<(u32, String)>>,
    size: usize,
}

impl Default for JavaHashMap {
    fn default() -> Self {
        JavaHashMap::with_initial(16)
    }
}

impl JavaHashMap {
    #[must_use]
    pub fn new() -> Self {
        JavaHashMap::default()
    }

    /// `new HashMap<>(initialCapacity)`: the table is allocated
    /// lazily at `tableSizeFor(initialCapacity)` on first put.
    #[must_use]
    pub fn with_capacity(initial: usize) -> Self {
        JavaHashMap::with_initial(table_size_for(initial.max(1)))
    }

    fn with_initial(capacity: usize) -> Self {
        JavaHashMap {
            capacity: 0,
            threshold: capacity,
            initial_capacity: capacity.max(1),
            buckets: Vec::new(),
            size: 0,
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.size
    }
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    fn allocate(&mut self) {
        if self.capacity == 0 {
            self.capacity = self.initial_capacity;
            self.threshold = self.capacity * 3 / 4;
            self.buckets = vec![Vec::new(); self.capacity];
        }
    }

    /// `put` returning whether the key was newly inserted.
    /// Replacement keeps the node's bucket slot.
    pub fn put(&mut self, key: &str) -> bool {
        self.allocate();
        let hash = spread(java_string_hash(key));
        let idx = (hash as usize) & (self.capacity - 1);
        if self.buckets[idx].iter().any(|(_, k)| k == key) {
            return false;
        }
        self.buckets[idx].push((hash, key.to_string()));
        self.size += 1;
        if self.size > self.threshold {
            self.resize();
        }
        true
    }

    #[must_use]
    pub fn contains(&self, key: &str) -> bool {
        if self.capacity == 0 {
            return false;
        }
        let hash = spread(java_string_hash(key));
        let idx = (hash as usize) & (self.capacity - 1);
        self.buckets[idx].iter().any(|(_, k)| k == key)
    }

    /// `remove`: unlinks the node, preserving sibling order.
    pub fn remove(&mut self, key: &str) -> bool {
        if self.capacity == 0 {
            return false;
        }
        let hash = spread(java_string_hash(key));
        let idx = (hash as usize) & (self.capacity - 1);
        let bucket = &mut self.buckets[idx];
        if let Some(pos) = bucket.iter().position(|(_, k)| k == key) {
            bucket.remove(pos);
            self.size -= 1;
            true
        } else {
            false
        }
    }

    fn resize(&mut self) {
        let old_cap = self.capacity;
        let new_cap = old_cap * 2;
        let mut grown: Vec<Vec<(u32, String)>> = vec![Vec::new(); new_cap];
        for (i, bucket) in std::mem::take(&mut self.buckets).into_iter().enumerate() {
            for node in bucket {
                let target = if node.0 & u32::try_from(old_cap).unwrap_or(u32::MAX) == 0 {
                    i
                } else {
                    i + old_cap
                };
                grown[target].push(node);
            }
        }
        self.buckets = grown;
        self.capacity = new_cap;
        self.threshold = new_cap * 3 / 4;
    }

    /// Keys in `HashMap` iteration order.
    #[must_use]
    pub fn iteration_order(&self) -> Vec<String> {
        self.buckets
            .iter()
            .flat_map(|b| b.iter().map(|(_, k)| k.clone()))
            .collect()
    }
}

/// Order-only helper: iteration order of a Java `HashMap` fed
/// `keys` (first-insert positions win) at the given explicit
/// initial capacity (`usize::MAX` = default constructor).
#[must_use]
pub fn hash_order(keys: &[&str], initial: usize) -> Vec<usize> {
    let mut map = if initial == usize::MAX {
        JavaHashMap::new()
    } else {
        JavaHashMap::with_capacity(initial)
    };
    for k in keys {
        map.put(k);
    }
    // Map each iterated key back to its first-insert position.
    map.iteration_order()
        .iter()
        .map(|k| keys.iter().position(|x| x == k).unwrap_or(0))
        .collect()
}
