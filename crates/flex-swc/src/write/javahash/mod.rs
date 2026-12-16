#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "Java HashMap model: signed spread hashes and small power-of-two table indices"
)]
//! Java `HashMap`/`HashSet` iteration-order simulation
//! (insert-only walks; callers deduplicate, as `put`-replace
//! keeps the surviving node's slot).
//!
//! `CatalogWriter` and `SwcDynamicArchive.save` iterate Java
//! hash collections, so a byte-faithful re-export must
//! reproduce their order. Java 8+ `HashMap` spreads the key
//! hash as `h ^ (h >>> 16)`, indexes buckets with
//! `(capacity - 1) & hash`, appends new nodes at the bucket
//! tail, and splits buckets lo/hi on resize, preserving
//! relative order. `HashSet` is a `HashMap` with a dummy
//! value, so the same walk applies. Bin treeification is
//! modelled in full (`tree.rs`, transcribed from
//! `java.util.HashMap`): a bin treeifies on the 9th insertion
//! (appending to an 8-node bin) at capacity >= 64 — below
//! that `treeifyBin` resizes instead — tree bins iterate in
//! linked order with root splices (`moveRootToFront`), and
//! resize splits untreeify each side at <= 6 nodes. Removal
//! is not modelled (these walks only insert); iterator
//! removal is likewise out of scope.

mod tree;

use tree::{
    balance_insertion, move_root_to_front, root_of, split_bin, split_plain, tree_dir, treeify_tree,
};

/// Add-to-bin treeify trigger width (`HashMap.TREEIFY_THRESHOLD`).
pub(super) const TREEIFY_THRESHOLD: usize = 8;
/// Split bins at or below this size untreeify (`UNTREEIFY_THRESHOLD`).
pub(super) const UNTREEIFY_THRESHOLD: usize = 6;
/// Smallest capacity that treeifies instead of resizing
/// (`MIN_TREEIFY_CAPACITY`).
const MIN_TREEIFY_CAPACITY: usize = 64;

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
    let mut unique: Vec<(Option<&str>, i32, usize)> = Vec::new();
    for (i, key) in keys.iter().enumerate() {
        if unique.iter().any(|(k, _, _)| k == key) {
            continue;
        }
        let hash = key.map_or(0, java_string_hash);
        unique.push((*key, spread(hash) as i32, i));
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
/// walks two hash stages. (Legacy `Hashtable` has no
/// treeification; unchanged.)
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
/// (`HashMap.resize`, `HashMap.java:696-746`); bins treeify as
/// described in the module docs.
fn order_by_insertion(nodes: Vec<(Option<&str>, i32, usize)>) -> Vec<usize> {
    let mut sim = OrderSim::default();
    for (key, hash, pos) in nodes {
        sim.insert(key.map(str::to_string), hash, pos);
    }
    sim.positions()
}

/// Arena node for the insert-only walk: a plain bin link, or a
/// `TreeNode` when `tree`.
struct Node {
    key: Option<String>,
    hash: i32,
    pos: usize,
    next: Option<usize>,
    prev: Option<usize>,
    parent: Option<usize>,
    left: Option<usize>,
    right: Option<usize>,
    red: bool,
    tree: bool,
}

/// Insert-only `HashMap` walk returning caller positions.
#[derive(Default)]
struct OrderSim {
    nodes: Vec<Node>,
    bins: Vec<Option<usize>>,
    capacity: usize,
    threshold: usize,
    size: usize,
}

impl OrderSim {
    fn positions(&self) -> Vec<usize> {
        let mut out = Vec::with_capacity(self.size);
        for bin in &self.bins {
            let mut cur = *bin;
            while let Some(c) = cur {
                out.push(self.nodes[c].pos);
                cur = self.nodes[c].next;
            }
        }
        out
    }

    fn push_node(
        &mut self,
        key: Option<String>,
        hash: i32,
        pos: usize,
        tree: bool,
        next: Option<usize>,
    ) -> usize {
        self.nodes.push(Node {
            key,
            hash,
            pos,
            next,
            prev: None,
            parent: None,
            left: None,
            right: None,
            red: false,
            tree,
        });
        self.nodes.len() - 1
    }

    /// Insert a distinct key (`putVal`): empty bin, tree bin
    /// (`putTreeVal`), or linked-bin tail append with the
    /// `treeifyBin` trigger on an 8-node bin.
    fn insert(&mut self, key: Option<String>, hash: i32, pos: usize) {
        if self.capacity == 0 {
            self.capacity = 16;
            self.threshold = 12;
            self.bins = vec![None; 16];
        }
        let idx = (self.capacity - 1) & (hash as u32 as usize);
        let Some(head) = self.bins[idx] else {
            let node = self.push_node(key, hash, pos, false, None);
            self.bins[idx] = Some(node);
            self.finish_insert();
            return;
        };
        if self.nodes[head].tree {
            self.put_tree_val(head, key, hash, pos);
            self.finish_insert();
            return;
        }
        let mut bin_count = 0usize;
        let mut cur = head;
        loop {
            match self.nodes[cur].next {
                None => {
                    let node = self.push_node(key, hash, pos, false, None);
                    self.nodes[cur].next = Some(node);
                    if bin_count >= TREEIFY_THRESHOLD - 1 {
                        self.treeify_bin(idx);
                    }
                    break;
                }
                Some(e) => {
                    cur = e;
                    bin_count += 1;
                }
            }
        }
        self.finish_insert();
    }

    fn finish_insert(&mut self) {
        self.size += 1;
        if self.size > self.threshold {
            self.resize();
        }
    }

    /// `TreeNode.putTreeVal`: descend by (signed hash,
    /// `compareTo`), splice after the tree parent in the linked
    /// list, rebalance, move the root to the front.
    fn put_tree_val(&mut self, head: usize, key: Option<String>, hash: i32, pos: usize) {
        let mut root = if self.nodes[head].parent.is_some() {
            root_of(&self.nodes, head)
        } else {
            head
        };
        let mut p = root;
        loop {
            let dir = tree_dir(key.as_deref(), hash, &self.nodes[p]);
            let xp = p;
            let child = if dir <= 0 {
                self.nodes[p].left
            } else {
                self.nodes[p].right
            };
            if let Some(c) = child {
                p = c;
            } else {
                let xpn = self.nodes[xp].next;
                let x = self.push_node(key, hash, pos, true, xpn);
                if dir <= 0 {
                    self.nodes[xp].left = Some(x);
                } else {
                    self.nodes[xp].right = Some(x);
                }
                self.nodes[xp].next = Some(x);
                self.nodes[x].parent = Some(xp);
                self.nodes[x].prev = Some(xp);
                if let Some(xpn) = xpn {
                    self.nodes[xpn].prev = Some(x);
                }
                root = balance_insertion(&mut self.nodes, root, x);
                move_root_to_front(&mut self.nodes, &mut self.bins, self.capacity, root);
                break;
            }
        }
    }

    /// `HashMap.treeifyBin`: below [`MIN_TREEIFY_CAPACITY`]
    /// resize instead; else chain nodes become `TreeNode`s in
    /// the same linked order and `treeify` builds the tree.
    fn treeify_bin(&mut self, idx: usize) {
        if self.capacity < MIN_TREEIFY_CAPACITY {
            self.resize();
            return;
        }
        let Some(head) = self.bins[idx] else {
            return;
        };
        let mut prev = None;
        let mut cur = Some(head);
        while let Some(c) = cur {
            let next = self.nodes[c].next;
            self.nodes[c].tree = true;
            self.nodes[c].parent = None;
            self.nodes[c].left = None;
            self.nodes[c].right = None;
            self.nodes[c].red = false;
            self.nodes[c].prev = prev;
            prev = Some(c);
            cur = next;
        }
        treeify_tree(&mut self.nodes, &mut self.bins, self.capacity, head);
    }

    /// `HashMap.resize`: doubling with lo/hi splits (tree bins
    /// via `TreeNode.split`).
    fn resize(&mut self) {
        let old_cap = self.capacity;
        let new_cap = old_cap * 2;
        let new_threshold = if old_cap >= 16 {
            self.threshold * 2
        } else {
            new_cap * 3 / 4
        };
        let mut new_bins: Vec<Option<usize>> = vec![None; new_cap];
        let old_bins = std::mem::take(&mut self.bins);
        for (j, head) in old_bins.into_iter().enumerate() {
            let Some(e) = head else {
                continue;
            };
            if self.nodes[e].next.is_none() {
                let i = (self.nodes[e].hash as u32 as usize) & (new_cap - 1);
                new_bins[i] = Some(e);
            } else if self.nodes[e].tree {
                split_bin(&mut self.nodes, &mut new_bins, new_cap, e, j, old_cap);
            } else {
                split_plain(&mut self.nodes, &mut new_bins, e, j, old_cap);
            }
        }
        self.bins = new_bins;
        self.capacity = new_cap;
        self.threshold = new_threshold;
    }
}
