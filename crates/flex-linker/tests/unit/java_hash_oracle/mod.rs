#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "oracle transcription of JDK spread hashes (signed i32 bit patterns)"
)]
//! Independent test oracle for the `java_hash` simulation: a
//! second, literal transcription of `java.util.HashMap`
//! (`putVal`/`resize`/`treeifyBin`, `TreeNode.treeify`/
//! `putTreeVal`/`balanceInsertion`/`balanceDeletion`/
//! `moveRootToFront`/`split`/`untreeify`/`removeTreeNode`)
//! written straight from the JDK source text. It shares no code
//! with the production simulation (which factors the deletion
//! fix-up arms); expected orders in `java_hash_tree` are
//! computed here and cross-checked against segments recorded
//! from a real JVM (Java 8 and 17 agree on them).

mod remove;
mod tree;

use std::cmp::Ordering;

/// `String.hashCode` over UTF-16 code units, wrapping i32 bits
/// held in u32.
fn string_hash_u(s: &str) -> u32 {
    let mut h: u32 = 0;
    for unit in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(u32::from(unit));
    }
    h
}

/// Signed spread hash (`HashMap.hash`: `h ^ (h >>> 16)`).
#[must_use]
pub fn spread_hash(key: &str) -> i32 {
    let h = string_hash_u(key);
    (h ^ (h >> 16)) as i32
}

/// Bucket index of `key` at table capacity `cap`.
#[must_use]
pub fn bucket_of(key: &str, cap: usize) -> usize {
    (spread_hash(key) as u32 as usize) & (cap - 1)
}

/// `String.compareTo` as -1/0/+1.
pub(super) fn cmp_str(a: &str, b: &str) -> i32 {
    match a.encode_utf16().cmp(b.encode_utf16()) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

pub(super) const TREEIFY_THRESHOLD: usize = 8;
pub(super) const UNTREEIFY_THRESHOLD: usize = 6;
pub(super) const MIN_TREEIFY_CAPACITY: usize = 64;

#[derive(Clone)]
pub(super) struct ONode {
    pub(super) key: String,
    pub(super) hash: i32,
    pub(super) next: Option<usize>,
    pub(super) prev: Option<usize>,
    pub(super) parent: Option<usize>,
    pub(super) left: Option<usize>,
    pub(super) right: Option<usize>,
    pub(super) red: bool,
    pub(super) tree: bool,
}

/// Oracle `HashMap<String, ()>` iteration order.
#[derive(Default)]
pub struct OracleHashMap {
    pub(super) nodes: Vec<ONode>,
    pub(super) bins: Vec<Option<usize>>,
    pub(super) cap: usize,
    pub(super) threshold: usize,
    pub(super) size: usize,
}

impl OracleHashMap {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.size
    }

    #[must_use]
    pub fn order(&self) -> Vec<String> {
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

    pub(super) fn add_node(
        &mut self,
        key: &str,
        hash: i32,
        tree: bool,
        next: Option<usize>,
    ) -> usize {
        self.nodes.push(ONode {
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

    pub(super) fn root_of(&self, x: usize) -> usize {
        let mut r = x;
        while let Some(p) = self.nodes[r].parent {
            r = p;
        }
        r
    }

    pub(super) fn dir_of(&self, key: &str, hash: i32, p: usize) -> i32 {
        match self.nodes[p].hash.cmp(&hash) {
            Ordering::Greater => -1,
            Ordering::Less => 1,
            Ordering::Equal => cmp_str(key, &self.nodes[p].key),
        }
    }

    fn treeify_bin(&mut self, idx: usize) {
        if self.cap < MIN_TREEIFY_CAPACITY {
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
        let cap = self.cap;
        let mut bins = std::mem::take(&mut self.bins);
        self.treeify(&mut bins, cap, head);
        self.bins = bins;
    }

    fn resize(&mut self) {
        if self.cap == 0 {
            self.cap = 16;
            self.threshold = 12;
            self.bins = vec![None; 16];
            return;
        }
        let old_cap = self.cap;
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
                self.split(&mut new_bins, new_cap, e, j, old_cap);
            } else {
                let (mut lo_head, mut lo_tail, mut hi_head, mut hi_tail): (
                    Option<usize>,
                    Option<usize>,
                    Option<usize>,
                    Option<usize>,
                ) = (None, None, None, None);
                let mut cur = Some(e);
                while let Some(c) = cur {
                    let next = self.nodes[c].next;
                    if (self.nodes[c].hash as u32 as usize) & old_cap == 0 {
                        if lo_tail.is_none() {
                            lo_head = Some(c);
                        } else if let Some(t) = lo_tail {
                            self.nodes[t].next = Some(c);
                        }
                        lo_tail = Some(c);
                    } else {
                        if hi_tail.is_none() {
                            hi_head = Some(c);
                        } else if let Some(t) = hi_tail {
                            self.nodes[t].next = Some(c);
                        }
                        hi_tail = Some(c);
                    }
                    cur = next;
                }
                if let Some(t) = lo_tail {
                    self.nodes[t].next = None;
                    new_bins[j] = lo_head;
                }
                if let Some(t) = hi_tail {
                    self.nodes[t].next = None;
                    new_bins[j + old_cap] = hi_head;
                }
            }
        }
        self.bins = new_bins;
        self.cap = new_cap;
        self.threshold = new_threshold;
    }

    /// `HashMap.put` (value ignored); true if newly inserted.
    pub fn put(&mut self, key: &str) -> bool {
        let hash = spread_hash(key);
        if self.cap == 0 {
            self.resize();
        }
        let idx = bucket_of(key, self.cap);
        let Some(head) = self.bins[idx] else {
            let node = self.add_node(key, hash, false, None);
            self.bins[idx] = Some(node);
            self.size += 1;
            if self.size > self.threshold {
                self.resize();
            }
            return true;
        };
        if self.nodes[head].hash == hash && self.nodes[head].key == key {
            return false;
        }
        if self.nodes[head].tree {
            if self.put_tree_val(head, hash, key).is_some() {
                return false;
            }
        } else {
            let mut bin_count = 0usize;
            let mut cur = head;
            loop {
                match self.nodes[cur].next {
                    None => {
                        let node = self.add_node(key, hash, false, None);
                        self.nodes[cur].next = Some(node);
                        if bin_count >= TREEIFY_THRESHOLD - 1 {
                            self.treeify_bin(idx);
                        }
                        break;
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
        self.size += 1;
        if self.size > self.threshold {
            self.resize();
        }
        true
    }

    /// `HashMap.remove`; true if present.
    pub fn remove(&mut self, key: &str) -> bool {
        if self.cap == 0 {
            return false;
        }
        let hash = spread_hash(key);
        let idx = bucket_of(key, self.cap);
        let Some(head) = self.bins[idx] else {
            return false;
        };
        let (mut node, mut pred) = (None, None);
        if self.nodes[head].hash == hash && self.nodes[head].key == key {
            node = Some(head);
        } else if self.nodes[head].next.is_some() {
            if self.nodes[head].tree {
                let root = if self.nodes[head].parent.is_some() {
                    self.root_of(head)
                } else {
                    head
                };
                node = self.find(root, hash, key);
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
            self.remove_tree_node(node);
        } else if node == head {
            self.bins[idx] = self.nodes[node].next;
        } else if let Some(pred) = pred {
            self.nodes[pred].next = self.nodes[node].next;
        }
        self.size -= 1;
        true
    }
}

/// First `count` names `"{prefix}{i}"` (i ascending) landing in
/// `bucket` at capacity `cap`.
pub fn colliders_at(cap: usize, bucket: usize, count: usize, prefix: &str) -> Vec<String> {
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

/// First `n` names `"{prefix}{i}"` avoiding `bucket` at `cap`
/// (`bucket == usize::MAX` keeps all).
pub fn fillers_avoiding(n: usize, cap: usize, bucket: usize, prefix: &str) -> Vec<String> {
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

/// Elements of `order` that belong to `keys`, in order.
pub fn segment(order: &[String], keys: &[String]) -> Vec<String> {
    order.iter().filter(|k| keys.contains(k)).cloned().collect()
}
