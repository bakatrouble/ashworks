//! Oracle tree insertion mechanics (literal JDK transcription).

use super::{OracleHashMap, UNTREEIFY_THRESHOLD, cmp_str};

impl OracleHashMap {
    pub(super) fn move_root_to_front(
        &mut self,
        bins: &mut [Option<usize>],
        cap: usize,
        root: usize,
    ) {
        if cap == 0 {
            return;
        }
        let index = (cap - 1) & (self.nodes[root].hash as u32 as usize);
        let first = bins[index];
        if first == Some(root) {
            return;
        }
        bins[index] = Some(root);
        let rp = self.nodes[root].prev;
        let rn = self.nodes[root].next;
        if let Some(rn) = rn {
            self.nodes[rn].prev = rp;
        }
        if let Some(rp) = rp {
            self.nodes[rp].next = rn;
        }
        if let Some(f) = first {
            self.nodes[f].prev = Some(root);
        }
        self.nodes[root].next = first;
        self.nodes[root].prev = None;
    }

    pub(super) fn rotate_left(&mut self, mut root: usize, p: usize) -> usize {
        let Some(r) = self.nodes[p].right else {
            return root;
        };
        self.nodes[p].right = self.nodes[r].left;
        if let Some(rl) = self.nodes[p].right {
            self.nodes[rl].parent = Some(p);
        }
        let pp = self.nodes[p].parent;
        self.nodes[r].parent = pp;
        match pp {
            None => {
                root = r;
                self.nodes[root].red = false;
            }
            Some(pp) => {
                if self.nodes[pp].left == Some(p) {
                    self.nodes[pp].left = Some(r);
                } else {
                    self.nodes[pp].right = Some(r);
                }
            }
        }
        self.nodes[r].left = Some(p);
        self.nodes[p].parent = Some(r);
        root
    }

    pub(super) fn rotate_right(&mut self, mut root: usize, p: usize) -> usize {
        let Some(l) = self.nodes[p].left else {
            return root;
        };
        self.nodes[p].left = self.nodes[l].right;
        if let Some(lr) = self.nodes[p].left {
            self.nodes[lr].parent = Some(p);
        }
        let pp = self.nodes[p].parent;
        self.nodes[l].parent = pp;
        match pp {
            None => {
                root = l;
                self.nodes[root].red = false;
            }
            Some(pp) => {
                if self.nodes[pp].right == Some(p) {
                    self.nodes[pp].right = Some(l);
                } else {
                    self.nodes[pp].left = Some(l);
                }
            }
        }
        self.nodes[l].right = Some(p);
        self.nodes[p].parent = Some(l);
        root
    }

    #[allow(
        clippy::cognitive_complexity,
        reason = "literal JDK balanceInsertion transcription (oracle)"
    )]
    pub(super) fn balance_insertion(&mut self, mut root: usize, mut x: usize) -> usize {
        self.nodes[x].red = true;
        loop {
            let Some(xp) = self.nodes[x].parent else {
                self.nodes[x].red = false;
                return x;
            };
            let Some(xpp) = self.nodes[xp].parent else {
                return root;
            };
            if !self.nodes[xp].red {
                return root;
            }
            if self.nodes[xpp].left == Some(xp) {
                if self.nodes[xpp].right.is_some_and(|u| self.nodes[u].red) {
                    if let Some(u) = self.nodes[xpp].right {
                        self.nodes[u].red = false;
                    }
                    self.nodes[xp].red = false;
                    self.nodes[xpp].red = true;
                    x = xpp;
                    continue;
                }
                let (mut xp, mut xpp) = (Some(xp), Some(xpp));
                if self.nodes[xp.unwrap()].right == Some(x) {
                    root = self.rotate_left(root, xp.unwrap());
                    x = xp.unwrap();
                    xp = self.nodes[x].parent;
                    xpp = xp.and_then(|p| self.nodes[p].parent);
                }
                if let Some(xp) = xp {
                    self.nodes[xp].red = false;
                    if let Some(xpp) = xpp {
                        self.nodes[xpp].red = true;
                        root = self.rotate_right(root, xpp);
                    }
                }
            } else {
                if self.nodes[xpp].left.is_some_and(|u| self.nodes[u].red) {
                    if let Some(u) = self.nodes[xpp].left {
                        self.nodes[u].red = false;
                    }
                    self.nodes[xp].red = false;
                    self.nodes[xpp].red = true;
                    x = xpp;
                    continue;
                }
                let (mut xp, mut xpp) = (Some(xp), Some(xpp));
                if self.nodes[xp.unwrap()].left == Some(x) {
                    root = self.rotate_right(root, xp.unwrap());
                    x = xp.unwrap();
                    xp = self.nodes[x].parent;
                    xpp = xp.and_then(|p| self.nodes[p].parent);
                }
                if let Some(xp) = xp {
                    self.nodes[xp].red = false;
                    if let Some(xpp) = xpp {
                        self.nodes[xpp].red = true;
                        root = self.rotate_left(root, xpp);
                    }
                }
            }
        }
    }

    pub(super) fn treeify(&mut self, bins: &mut [Option<usize>], cap: usize, head: usize) {
        self.nodes[head].left = None;
        self.nodes[head].right = None;
        self.nodes[head].parent = None;
        self.nodes[head].red = false;
        let mut root = head;
        let mut cur = self.nodes[head].next;
        while let Some(x) = cur {
            let next = self.nodes[x].next;
            self.nodes[x].left = None;
            self.nodes[x].right = None;
            let mut p = root;
            loop {
                let dir = self.dir_of(&self.nodes[x].key.clone(), self.nodes[x].hash, p);
                let xp = p;
                let child = if dir <= 0 {
                    self.nodes[p].left
                } else {
                    self.nodes[p].right
                };
                if let Some(c) = child {
                    p = c;
                } else {
                    self.nodes[x].parent = Some(xp);
                    if dir <= 0 {
                        self.nodes[xp].left = Some(x);
                    } else {
                        self.nodes[xp].right = Some(x);
                    }
                    root = self.balance_insertion(root, x);
                    break;
                }
            }
            cur = next;
        }
        self.move_root_to_front(bins, cap, root);
    }

    pub(super) fn untreeify(&mut self, head: usize) -> usize {
        let mut cur = Some(head);
        while let Some(q) = cur {
            let next = self.nodes[q].next;
            self.nodes[q].tree = false;
            self.nodes[q].prev = None;
            self.nodes[q].parent = None;
            self.nodes[q].left = None;
            self.nodes[q].right = None;
            self.nodes[q].red = false;
            cur = next;
        }
        head
    }

    pub(super) fn find(&self, start: usize, hash: i32, key: &str) -> Option<usize> {
        let mut cur = Some(start);
        while let Some(p) = cur {
            let ph = self.nodes[p].hash;
            let pl = self.nodes[p].left;
            let pr = self.nodes[p].right;
            if ph > hash {
                cur = pl;
            } else if ph < hash {
                cur = pr;
            } else if self.nodes[p].key == key {
                return Some(p);
            } else if pl.is_none() {
                cur = pr;
            } else if pr.is_none() {
                cur = pl;
            } else {
                let d = cmp_str(key, &self.nodes[p].key);
                if d < 0 {
                    cur = pl;
                } else if d > 0 {
                    cur = pr;
                } else if let Some(r) = pr
                    && let Some(q) = self.find(r, hash, key)
                {
                    return Some(q);
                } else {
                    cur = pl;
                }
            }
        }
        None
    }

    pub(super) fn put_tree_val(&mut self, head: usize, hash: i32, key: &str) -> Option<usize> {
        let mut root = if self.nodes[head].parent.is_some() {
            self.root_of(head)
        } else {
            head
        };
        let mut p = root;
        loop {
            if self.nodes[p].hash == hash && self.nodes[p].key == key {
                return Some(p);
            }
            let dir = self.dir_of(key, hash, p);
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
                let x = self.add_node(key, hash, true, xpn);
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
                root = self.balance_insertion(root, x);
                let cap = self.cap;
                let mut bins = std::mem::take(&mut self.bins);
                self.move_root_to_front(&mut bins, cap, root);
                self.bins = bins;
                return None;
            }
        }
    }

    #[allow(clippy::too_many_arguments, reason = "JDK split signature")]
    pub(super) fn split(
        &mut self,
        new_bins: &mut [Option<usize>],
        new_cap: usize,
        head: usize,
        index: usize,
        bit: usize,
    ) {
        let (mut lo_head, mut lo_tail, mut hi_head, mut hi_tail): (
            Option<usize>,
            Option<usize>,
            Option<usize>,
            Option<usize>,
        ) = (None, None, None, None);
        let (mut lc, mut hc) = (0usize, 0usize);
        let mut cur = Some(head);
        while let Some(e) = cur {
            let next = self.nodes[e].next;
            self.nodes[e].next = None;
            if (self.nodes[e].hash as u32 as usize) & bit == 0 {
                self.nodes[e].prev = lo_tail;
                if lo_tail.is_none() {
                    lo_head = Some(e);
                } else if let Some(t) = lo_tail {
                    self.nodes[t].next = Some(e);
                }
                lo_tail = Some(e);
                lc += 1;
            } else {
                self.nodes[e].prev = hi_tail;
                if hi_tail.is_none() {
                    hi_head = Some(e);
                } else if let Some(t) = hi_tail {
                    self.nodes[t].next = Some(e);
                }
                hi_tail = Some(e);
                hc += 1;
            }
            cur = next;
        }
        if let Some(lo_head) = lo_head {
            if lc <= UNTREEIFY_THRESHOLD {
                new_bins[index] = Some(self.untreeify(lo_head));
            } else {
                new_bins[index] = Some(lo_head);
                if hi_head.is_some() {
                    self.treeify(new_bins, new_cap, lo_head);
                }
            }
        }
        if let Some(hi_head) = hi_head {
            if hc <= UNTREEIFY_THRESHOLD {
                new_bins[index + bit] = Some(self.untreeify(hi_head));
            } else {
                new_bins[index + bit] = Some(hi_head);
                if lo_head.is_some() {
                    self.treeify(new_bins, new_cap, hi_head);
                }
            }
        }
    }
}
