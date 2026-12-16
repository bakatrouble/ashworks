//! Oracle tree deletion mechanics (literal JDK transcription).

use super::OracleHashMap;

impl OracleHashMap {
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "literal JDK balanceDeletion transcription (oracle)"
    )]
    pub(super) fn balance_deletion(&mut self, mut root: usize, mut cur: Option<usize>) -> usize {
        loop {
            let Some(x) = cur else {
                return root;
            };
            if x == root {
                return root;
            }
            let Some(xp) = self.nodes[x].parent else {
                self.nodes[x].red = false;
                return x;
            };
            if self.nodes[x].red {
                self.nodes[x].red = false;
                return root;
            }
            if self.nodes[xp].left == Some(x) {
                let mut xpr = self.nodes[xp].right;
                if xpr.is_some_and(|u| self.nodes[u].red) {
                    if let Some(u) = xpr {
                        self.nodes[u].red = false;
                    }
                    self.nodes[xp].red = true;
                    root = self.rotate_left(root, xp);
                    xpr = self.nodes[x].parent.and_then(|p| self.nodes[p].right);
                }
                match xpr {
                    None => cur = Some(xp),
                    Some(xpr) => {
                        let sl = self.nodes[xpr].left;
                        let sr = self.nodes[xpr].right;
                        if sr.is_none_or(|u| !self.nodes[u].red)
                            && sl.is_none_or(|u| !self.nodes[u].red)
                        {
                            self.nodes[xpr].red = true;
                            cur = Some(xp);
                            continue;
                        }
                        let (mut xp, mut xpr) = (Some(xp), Some(xpr));
                        if sr.is_none_or(|u| !self.nodes[u].red) {
                            if let Some(sl) = sl {
                                self.nodes[sl].red = false;
                            }
                            self.nodes[xpr.unwrap()].red = true;
                            root = self.rotate_right(root, xpr.unwrap());
                            xp = self.nodes[x].parent;
                            xpr = xp.and_then(|p| self.nodes[p].right);
                        }
                        if let Some(xpr) = xpr {
                            self.nodes[xpr].red = xp.is_some_and(|p| self.nodes[p].red);
                            if let Some(sr) = self.nodes[xpr].right {
                                self.nodes[sr].red = false;
                            }
                        }
                        if let Some(xp) = xp {
                            self.nodes[xp].red = false;
                            root = self.rotate_left(root, xp);
                        }
                        cur = Some(root);
                    }
                }
            } else {
                let mut xpl = self.nodes[xp].left;
                if xpl.is_some_and(|u| self.nodes[u].red) {
                    if let Some(u) = xpl {
                        self.nodes[u].red = false;
                    }
                    self.nodes[xp].red = true;
                    root = self.rotate_right(root, xp);
                    xpl = self.nodes[x].parent.and_then(|p| self.nodes[p].left);
                }
                match xpl {
                    None => cur = Some(xp),
                    Some(xpl) => {
                        let sl = self.nodes[xpl].left;
                        let sr = self.nodes[xpl].right;
                        if sl.is_none_or(|u| !self.nodes[u].red)
                            && sr.is_none_or(|u| !self.nodes[u].red)
                        {
                            self.nodes[xpl].red = true;
                            cur = Some(xp);
                            continue;
                        }
                        let (mut xp, mut xpl) = (Some(xp), Some(xpl));
                        if sl.is_none_or(|u| !self.nodes[u].red) {
                            if let Some(sr) = sr {
                                self.nodes[sr].red = false;
                            }
                            self.nodes[xpl.unwrap()].red = true;
                            root = self.rotate_left(root, xpl.unwrap());
                            xp = self.nodes[x].parent;
                            xpl = xp.and_then(|p| self.nodes[p].left);
                        }
                        if let Some(xpl) = xpl {
                            self.nodes[xpl].red = xp.is_some_and(|p| self.nodes[p].red);
                            if let Some(sl) = self.nodes[xpl].left {
                                self.nodes[sl].red = false;
                            }
                        }
                        if let Some(xp) = xp {
                            self.nodes[xp].red = false;
                            root = self.rotate_right(root, xp);
                        }
                        cur = Some(root);
                    }
                }
            }
        }
    }

    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "literal JDK removeTreeNode transcription (oracle)"
    )]
    pub(super) fn remove_tree_node(&mut self, this: usize) {
        let cap = self.cap;
        let index = (cap - 1) & (self.nodes[this].hash as u32 as usize);
        let mut first = self.bins[index];
        let mut root = first;
        let succ = self.nodes[this].next;
        let pred = self.nodes[this].prev;
        if pred.is_none() {
            self.bins[index] = succ;
            first = succ;
        } else if let Some(pred) = pred {
            self.nodes[pred].next = succ;
        }
        if let Some(succ) = succ {
            self.nodes[succ].prev = pred;
        }
        let Some(first) = first else {
            return;
        };
        if let Some(r) = root
            && self.nodes[r].parent.is_some()
        {
            root = Some(self.root_of(r));
        }
        let too_small = match root {
            None => true,
            Some(r) => match self.nodes[r].left {
                None => true,
                Some(l) => self.nodes[r].right.is_none() || self.nodes[l].left.is_none(),
            },
        };
        if too_small {
            self.bins[index] = Some(self.untreeify(first));
            return;
        }
        let Some(mut root) = root else {
            return;
        };
        let p = this;
        let replacement = match (self.nodes[p].left, self.nodes[p].right) {
            (Some(pl), Some(pr)) => {
                let mut s = pr;
                while let Some(sl) = self.nodes[s].left {
                    s = sl;
                }
                let c = self.nodes[s].red;
                self.nodes[s].red = self.nodes[p].red;
                self.nodes[p].red = c;
                let sr = self.nodes[s].right;
                let pp = self.nodes[p].parent;
                if s == pr {
                    self.nodes[p].parent = Some(s);
                    self.nodes[s].right = Some(p);
                } else {
                    let sp = self.nodes[s].parent;
                    self.nodes[p].parent = sp;
                    if let Some(sp) = sp {
                        if self.nodes[sp].left == Some(s) {
                            self.nodes[sp].left = Some(p);
                        } else {
                            self.nodes[sp].right = Some(p);
                        }
                    }
                    self.nodes[s].right = Some(pr);
                    self.nodes[pr].parent = Some(s);
                }
                self.nodes[p].left = None;
                self.nodes[p].right = sr;
                if let Some(sr) = sr {
                    self.nodes[sr].parent = Some(p);
                }
                self.nodes[s].left = Some(pl);
                self.nodes[pl].parent = Some(s);
                self.nodes[s].parent = pp;
                match pp {
                    None => root = s,
                    Some(pp) => {
                        if self.nodes[pp].left == Some(p) {
                            self.nodes[pp].left = Some(s);
                        } else {
                            self.nodes[pp].right = Some(s);
                        }
                    }
                }
                sr.unwrap_or(p)
            }
            (Some(l), None) => l,
            (None, Some(r)) => r,
            (None, None) => p,
        };
        if replacement != p {
            let pp = self.nodes[p].parent;
            self.nodes[replacement].parent = pp;
            match pp {
                None => {
                    root = replacement;
                    self.nodes[root].red = false;
                }
                Some(pp) => {
                    if self.nodes[pp].left == Some(p) {
                        self.nodes[pp].left = Some(replacement);
                    } else {
                        self.nodes[pp].right = Some(replacement);
                    }
                }
            }
            self.nodes[p].left = None;
            self.nodes[p].right = None;
            self.nodes[p].parent = None;
        }
        let r = if self.nodes[p].red {
            root
        } else {
            self.balance_deletion(root, Some(replacement))
        };
        if replacement == p {
            let pp = self.nodes[p].parent;
            self.nodes[p].parent = None;
            if let Some(pp) = pp {
                if self.nodes[pp].left == Some(p) {
                    self.nodes[pp].left = None;
                } else if self.nodes[pp].right == Some(p) {
                    self.nodes[pp].right = None;
                }
            }
        }
        let mut bins = std::mem::take(&mut self.bins);
        self.move_root_to_front(&mut bins, cap, r);
        self.bins = bins;
    }
}
