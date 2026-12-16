#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "Java HashMap model: signed spread hashes and small power-of-two table indices"
)]
//! Java `HashSet<String>`/`HashMap<String, _>` iteration-order
//! simulation (the sets `CULinkable` builds for the
//! `DependencyWalker` edges, `CULinkable.java:42-47,122-124`):
//! Java 8+ `HashMap`, default capacity 16, load factor 0.75,
//! lo/hi resize splits, and full bin treeification (`tree.rs`,
//! `remove.rs`, transcribed from `java.util.HashMap`).
//!
//! JDK rules implemented (constants/methods in `HashMap.java`):
//! spread `h ^ (h >>> 16)` (`hash`); `putVal` appends to the
//! bin tail and calls `treeifyBin` when appending to a bin
//! already holding `TREEIFY_THRESHOLD` (8) nodes — the 9th
//! insertion treeifies, an 8-node bin stays a plain chain;
//! `treeifyBin` below `MIN_TREEIFY_CAPACITY` (64) resizes
//! instead; `TreeNode.treeify` builds the red-black tree in
//! linked order and moves its root to the linked-list front,
//! and `putTreeVal` splices new tree nodes after their tree
//! parent — tree bins iterate in linked order, *not* sorted
//! hash order; removal untreeifies on the JDK structural test
//! (root without a right child or left-left grandchild), and
//! split-on-resize untreeifies at `<= UNTREEIFY_THRESHOLD` (6).
//! Only the `movable` removal path (`HashMap.remove`) is
//! modelled; iterator-removal is out of scope.

mod remove;
mod tree;

use std::cmp::Ordering;

use remove::{find_tree, remove_tree_node};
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

/// Java `String.hashCode` over UTF-16 code units.
fn java_string_hash(s: &str) -> u32 {
    let mut h: u32 = 0;
    for unit in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(u32::from(unit));
    }
    h
}

/// Java `HashMap` spread: `h ^ (h >>> 16)`.
fn java_spread(h: u32) -> u32 {
    h ^ (h >> 16)
}

/// Java `String.compareTo` order (UTF-16 code-unit lexicographic).
pub(super) fn java_string_cmp(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// Spread hash of `key` as the signed `int` a node stores.
fn spread_hash(key: &str) -> i32 {
    java_spread(java_string_hash(key)) as i32
}

/// Arena node: plain bin link, or a `TreeNode` when `tree`
/// (tree links/`prev`/`red` live only then).
#[derive(Debug)]
struct Node {
    key: String,
    hash: i32,
    next: Option<usize>,
    prev: Option<usize>,
    parent: Option<usize>,
    left: Option<usize>,
    right: Option<usize>,
    red: bool,
    tree: bool,
}

/// A Java `HashSet<String>` reduced to its iteration order.
#[derive(Debug, Default)]
pub struct JavaHashSet {
    nodes: Vec<Node>,
    bins: Vec<Option<usize>>,
    capacity: usize,
    threshold: usize,
    size: usize,
}

impl JavaHashSet {
    /// Empty set; table allocated lazily on first insert.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.size
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// `HashSet.add`; an existing key keeps its slot.
    pub fn insert(&mut self, key: &str) -> bool {
        let hash = spread_hash(key);
        if self.capacity == 0 {
            self.resize();
        }
        let idx = (self.capacity - 1) & (hash as u32 as usize);
        let Some(head) = self.bins[idx] else {
            let node = self.push_node(key, hash, false, None);
            self.bins[idx] = Some(node);
            return self.finish_insert();
        };
        if self.nodes[head].hash == hash && self.nodes[head].key == key {
            return false;
        }
        if self.nodes[head].tree {
            if self.put_tree_val(head, hash, key).is_some() {
                return false;
            }
            return self.finish_insert();
        }
        let mut bin_count = 0usize;
        let mut cur = head;
        loop {
            match self.nodes[cur].next {
                None => {
                    let node = self.push_node(key, hash, false, None);
                    self.nodes[cur].next = Some(node);
                    if bin_count >= TREEIFY_THRESHOLD - 1 {
                        self.treeify_bin(idx);
                    }
                    return self.finish_insert();
                }
                Some(e) => {
                    if self.nodes[e].hash == hash && self.nodes[e].key == key {
                        return false;
                    }
                    cur = e;
                    bin_count += 1;
                }
            }
        }
    }

    /// `HashSet.remove`.
    pub fn remove(&mut self, key: &str) -> bool {
        if self.capacity == 0 {
            return false;
        }
        let hash = spread_hash(key);
        let idx = (self.capacity - 1) & (hash as u32 as usize);
        let Some(head) = self.bins[idx] else {
            return false;
        };
        let (mut node, mut pred) = (None, None);
        if self.nodes[head].hash == hash && self.nodes[head].key == key {
            node = Some(head);
        } else if self.nodes[head].next.is_some() {
            if self.nodes[head].tree {
                let root = if self.nodes[head].parent.is_some() {
                    root_of(&self.nodes, head)
                } else {
                    head
                };
                node = find_tree(&self.nodes, root, hash, key);
            } else {
                let mut cur = head;
                while let Some(e) = self.nodes[cur].next {
                    if self.nodes[e].hash == hash && self.nodes[e].key == key {
                        node = Some(e);
                        pred = Some(cur);
                        break;
                    }
                    cur = e;
                }
            }
        }
        let Some(node) = node else {
            return false;
        };
        if self.nodes[node].tree {
            remove_tree_node(&mut self.nodes, &mut self.bins, self.capacity, node);
        } else if node == head {
            self.bins[idx] = self.nodes[node].next;
        } else if let Some(pred) = pred {
            self.nodes[pred].next = self.nodes[node].next;
        }
        self.size -= 1;
        true
    }

    #[must_use]
    pub fn contains(&self, key: &str) -> bool {
        if self.capacity == 0 {
            return false;
        }
        let idx = (self.capacity - 1) & (spread_hash(key) as u32 as usize);
        let mut cur = self.bins[idx];
        while let Some(c) = cur {
            if self.nodes[c].key == key {
                return true;
            }
            cur = self.nodes[c].next;
        }
        false
    }

    /// Keys in `HashMap` iteration order.
    #[must_use]
    pub fn iteration_order(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(self.size);
        for bin in &self.bins {
            let mut cur = *bin;
            while let Some(c) = cur {
                out.push(self.nodes[c].key.clone());
                cur = self.nodes[c].next;
            }
        }
        out
    }

    fn push_node(&mut self, key: &str, hash: i32, tree: bool, next: Option<usize>) -> usize {
        self.nodes.push(Node {
            key: key.to_string(),
            hash,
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

    /// `putVal` post-insert: `if (++size > threshold) resize()`
    /// (a `treeifyBin` resize may already have doubled the
    /// threshold inside [`Self::insert`]).
    fn finish_insert(&mut self) -> bool {
        self.size += 1;
        if self.size > self.threshold {
            self.resize();
        }
        true
    }

    /// `TreeNode.putTreeVal` (`String` keys): descend by
    /// (signed hash, `compareTo`), splice the new node after
    /// its tree parent in the linked list, rebalance, move
    /// the root to the front. `Some(existing)` if present.
    fn put_tree_val(&mut self, head: usize, hash: i32, key: &str) -> Option<usize> {
        let mut root = if self.nodes[head].parent.is_some() {
            root_of(&self.nodes, head)
        } else {
            head
        };
        let mut p = root;
        loop {
            if self.nodes[p].hash == hash && self.nodes[p].key == key {
                return Some(p);
            }
            let dir = tree_dir(key, hash, &self.nodes[p]);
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
                let x = self.push_node(key, hash, true, xpn);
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
                return None;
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

    /// `HashMap.resize`: initial allocation (16/12) or doubling
    /// with lo/hi splits (tree bins via `TreeNode.split`).
    fn resize(&mut self) {
        if self.capacity == 0 {
            self.capacity = 16;
            self.threshold = 12;
            self.bins = vec![None; 16];
            return;
        }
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

/// Iteration order of a Java `HashSet<String>` built by
/// inserting `names` in order.
pub(crate) fn java_hashset_order(names: &[String]) -> Vec<String> {
    let mut set = JavaHashSet::new();
    for name in names {
        set.insert(name);
    }
    set.iteration_order()
}
