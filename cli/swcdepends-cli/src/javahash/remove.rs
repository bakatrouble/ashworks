//! `java.util.HashMap` `TreeNode` deletion mechanics (JDK 8+),
//! transcribed from `HashMap.java`: `removeTreeNode` (movable
//! path) and `balanceDeletion`. Arena indices play object
//! references; `None` plays `null`.

use std::cmp::Ordering;

use super::Node;
use super::java_string_cmp;
use super::tree::{move_root_to_front, root_of, rotate_left, rotate_right, untreeify};

/// `TreeNode.balanceDeletion` (CLR deletion fix-up); `x` is the
/// replacement node, possibly `None`.
#[allow(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "direct transcription of JDK TreeNode.balanceDeletion (CLR deletion fix-up)"
)]
pub(super) fn balance_deletion(
    nodes: &mut [Node],
    mut root: usize,
    mut cur: Option<usize>,
) -> usize {
    loop {
        let Some(x) = cur else {
            return root;
        };
        if x == root {
            return root;
        }
        let Some(xp) = nodes[x].parent else {
            nodes[x].red = false;
            return x;
        };
        if nodes[x].red {
            nodes[x].red = false;
            return root;
        }
        if nodes[xp].left == Some(x) {
            cur = Some(delete_left(nodes, &mut root, x, xp));
        } else {
            cur = Some(delete_right(nodes, &mut root, x, xp));
        }
    }
}

/// `balanceDeletion` left-child arm (sibling on the right).
fn delete_left(nodes: &mut [Node], root: &mut usize, x: usize, xp: usize) -> usize {
    let mut xpr = nodes[xp].right;
    if xpr.is_some_and(|u| nodes[u].red) {
        if let Some(u) = xpr {
            nodes[u].red = false;
        }
        nodes[xp].red = true;
        *root = rotate_left(nodes, *root, xp);
        xpr = nodes[x].parent.and_then(|p| nodes[p].right);
    }
    let Some(xpr) = xpr else {
        return xp;
    };
    let sl = nodes[xpr].left;
    let sr = nodes[xpr].right;
    if sr.is_none_or(|u| !nodes[u].red) && sl.is_none_or(|u| !nodes[u].red) {
        nodes[xpr].red = true;
        return xp;
    }
    let mut xp_opt = Some(xp);
    let mut sib = Some(xpr);
    if sr.is_none_or(|u| !nodes[u].red) {
        if let Some(sl) = sl {
            nodes[sl].red = false;
        }
        nodes[xpr].red = true;
        *root = rotate_right(nodes, *root, xpr);
        xp_opt = nodes[x].parent;
        sib = xp_opt.and_then(|p| nodes[p].right);
    }
    if let Some(sib2) = sib {
        nodes[sib2].red = xp_opt.is_some_and(|p| nodes[p].red);
        if let Some(sr2) = nodes[sib2].right {
            nodes[sr2].red = false;
        }
    }
    if let Some(xp2) = xp_opt {
        nodes[xp2].red = false;
        *root = rotate_left(nodes, *root, xp2);
    }
    *root
}

/// `balanceDeletion` right-child arm (sibling on the left);
/// mirror of [`delete_left`].
fn delete_right(nodes: &mut [Node], root: &mut usize, x: usize, xp: usize) -> usize {
    let mut xpl = nodes[xp].left;
    if xpl.is_some_and(|u| nodes[u].red) {
        if let Some(u) = xpl {
            nodes[u].red = false;
        }
        nodes[xp].red = true;
        *root = rotate_right(nodes, *root, xp);
        xpl = nodes[x].parent.and_then(|p| nodes[p].left);
    }
    let Some(xpl) = xpl else {
        return xp;
    };
    let sl = nodes[xpl].left;
    let sr = nodes[xpl].right;
    if sl.is_none_or(|u| !nodes[u].red) && sr.is_none_or(|u| !nodes[u].red) {
        nodes[xpl].red = true;
        return xp;
    }
    let mut xp_opt = Some(xp);
    let mut sib = Some(xpl);
    if sl.is_none_or(|u| !nodes[u].red) {
        if let Some(sr) = sr {
            nodes[sr].red = false;
        }
        nodes[xpl].red = true;
        *root = rotate_left(nodes, *root, xpl);
        xp_opt = nodes[x].parent;
        sib = xp_opt.and_then(|p| nodes[p].left);
    }
    if let Some(sib2) = sib {
        nodes[sib2].red = xp_opt.is_some_and(|p| nodes[p].red);
        if let Some(sl2) = nodes[sib2].left {
            nodes[sl2].red = false;
        }
    }
    if let Some(xp2) = xp_opt {
        nodes[xp2].red = false;
        *root = rotate_right(nodes, *root, xp2);
    }
    *root
}

/// `TreeNode.removeTreeNode` (movable path, as used by
/// `HashMap.remove`/`HashSet.remove`): unlink from the linked
/// list; untreeify when the remaining root shape is too small
/// (no right child, or no left-left grandchild — the JDK test
/// that fires somewhere between 2 and 6 nodes); otherwise swap
/// linkages with the successor, rebalance, move root to front.
#[allow(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "direct transcription of JDK TreeNode.removeTreeNode (movable path)"
)]
pub(super) fn remove_tree_node(
    nodes: &mut [Node],
    bins: &mut [Option<usize>],
    cap: usize,
    this: usize,
) {
    let index = (cap - 1) & (nodes[this].hash as u32 as usize);
    let mut first = bins[index];
    let mut root = first;
    let succ = nodes[this].next;
    let pred = nodes[this].prev;
    if pred.is_none() {
        bins[index] = succ;
        first = succ;
    } else if let Some(pred) = pred {
        nodes[pred].next = succ;
    }
    if let Some(succ) = succ {
        nodes[succ].prev = pred;
    }
    let Some(first) = first else {
        return;
    };
    if let Some(r) = root
        && nodes[r].parent.is_some()
    {
        root = Some(root_of(nodes, r));
    }
    let too_small = match root {
        None => true,
        Some(r) => match nodes[r].left {
            None => true,
            Some(l) => nodes[r].right.is_none() || nodes[l].left.is_none(),
        },
    };
    if too_small {
        bins[index] = Some(untreeify(nodes, first));
        return;
    }
    let Some(mut root) = root else {
        return;
    };
    let p = this;
    let replacement = match (nodes[p].left, nodes[p].right) {
        (Some(pl), Some(pr)) => {
            let mut s = pr;
            while let Some(sl) = nodes[s].left {
                s = sl;
            }
            let c = nodes[s].red;
            nodes[s].red = nodes[p].red;
            nodes[p].red = c;
            let sr = nodes[s].right;
            let pp = nodes[p].parent;
            if s == pr {
                nodes[p].parent = Some(s);
                nodes[s].right = Some(p);
            } else {
                let sp = nodes[s].parent;
                nodes[p].parent = sp;
                if let Some(sp) = sp {
                    if nodes[sp].left == Some(s) {
                        nodes[sp].left = Some(p);
                    } else {
                        nodes[sp].right = Some(p);
                    }
                }
                nodes[s].right = Some(pr);
                nodes[pr].parent = Some(s);
            }
            nodes[p].left = None;
            nodes[p].right = sr;
            if let Some(sr) = sr {
                nodes[sr].parent = Some(p);
            }
            nodes[s].left = Some(pl);
            nodes[pl].parent = Some(s);
            nodes[s].parent = pp;
            match pp {
                None => root = s,
                Some(pp) => {
                    if nodes[pp].left == Some(p) {
                        nodes[pp].left = Some(s);
                    } else {
                        nodes[pp].right = Some(s);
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
        let pp = nodes[p].parent;
        nodes[replacement].parent = pp;
        match pp {
            None => {
                root = replacement;
                nodes[root].red = false;
            }
            Some(pp) => {
                if nodes[pp].left == Some(p) {
                    nodes[pp].left = Some(replacement);
                } else {
                    nodes[pp].right = Some(replacement);
                }
            }
        }
        nodes[p].left = None;
        nodes[p].right = None;
        nodes[p].parent = None;
    }
    let r = if nodes[p].red {
        root
    } else {
        balance_deletion(nodes, root, Some(replacement))
    };
    if replacement == p {
        let pp = nodes[p].parent;
        nodes[p].parent = None;
        if let Some(pp) = pp {
            if nodes[pp].left == Some(p) {
                nodes[pp].left = None;
            } else if nodes[pp].right == Some(p) {
                nodes[pp].right = None;
            }
        }
    }
    move_root_to_front(nodes, bins, cap, r);
}

/// `TreeNode.find` from `start` (`getTreeNode` calls it on the
/// root). The equal-compare right-recursion cannot fire for
/// distinct `String` keys but is transcribed anyway.
pub(super) fn find_tree(nodes: &[Node], start: usize, hash: i32, key: &str) -> Option<usize> {
    let mut cur = Some(start);
    while let Some(p) = cur {
        let ph = nodes[p].hash;
        let pl = nodes[p].left;
        let pr = nodes[p].right;
        if ph > hash {
            cur = pl;
        } else if ph < hash {
            cur = pr;
        } else if nodes[p].key == key {
            return Some(p);
        } else if pl.is_none() {
            cur = pr;
        } else if pr.is_none() {
            cur = pl;
        } else {
            match java_string_cmp(key, &nodes[p].key) {
                Ordering::Less => cur = pl,
                Ordering::Greater => cur = pr,
                Ordering::Equal => {
                    if let Some(r) = pr
                        && let Some(q) = find_tree(nodes, r, hash, key)
                    {
                        return Some(q);
                    }
                    cur = pl;
                }
            }
        }
    }
    None
}
