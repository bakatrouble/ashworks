//! `java.util.HashMap` `TreeNode` insertion mechanics (JDK 8+)
//! for the insert-only walk in `super`: `treeify`, tree
//! insertion (`putTreeVal` via `balanceInsertion`),
//! `rotateLeft`/`rotateRight`, `moveRootToFront`, `split` and
//! the plain-bin lo/hi split, `untreeify`. Arena indices play
//! object references; `None` plays Java `null` links. This walk
//! is insert-only (callers deduplicate first), so no deletion
//! machinery is modelled here.

use std::cmp::Ordering;

use super::{Node, UNTREEIFY_THRESHOLD, java_string_cmp};

/// `(lo_head, lo_tail, hi_head, hi_tail)` accumulator for splits.
type Quad = (Option<usize>, Option<usize>, Option<usize>, Option<usize>);

/// Root of the tree containing `x` (`TreeNode.root`).
pub(super) fn root_of(nodes: &[Node], x: usize) -> usize {
    let mut r = x;
    while let Some(p) = nodes[r].parent {
        r = p;
    }
    r
}

/// Descent direction for a new key against node `p` in a tree
/// bin: signed spread-hash order, then `String.compareTo`
/// (UTF-16 units) on equal hashes. -1 = left, +1 = right.
/// Equal keys cannot occur (callers deduplicate), and a `None`
/// (null) key on either side falls back to a deterministic
/// null-smallest convention in place of the JDK's
/// identity-hash `tieBreakOrder` (nondeterministic in the JVM
/// itself; unreachable on consumer shapes — a treeified null
/// bin needs 9+ entries in bucket 0 at capacity >= 64).
pub(super) fn tree_dir(key: Option<&str>, hash: i32, other: &Node) -> i32 {
    match other.hash.cmp(&hash) {
        Ordering::Greater => -1,
        Ordering::Less => 1,
        Ordering::Equal => match (key, other.key.as_deref()) {
            (Some(k), Some(o)) => {
                if java_string_cmp(k, o) == Ordering::Less {
                    -1
                } else {
                    1
                }
            }
            (None, Some(_)) => -1,
            _ => 1,
        },
    }
}

/// `TreeNode.moveRootToFront`: splice `root` to the bin head.
pub(super) fn move_root_to_front(
    nodes: &mut [Node],
    bins: &mut [Option<usize>],
    cap: usize,
    root: usize,
) {
    if cap == 0 {
        return;
    }
    let index = (cap - 1) & (nodes[root].hash as u32 as usize);
    let first = bins[index];
    if first == Some(root) {
        return;
    }
    bins[index] = Some(root);
    let rp = nodes[root].prev;
    let rn = nodes[root].next;
    if let Some(rn) = rn {
        nodes[rn].prev = rp;
    }
    if let Some(rp) = rp {
        nodes[rp].next = rn;
    }
    if let Some(first) = first {
        nodes[first].prev = Some(root);
    }
    nodes[root].next = first;
    nodes[root].prev = None;
}

/// `TreeNode.rotateLeft` (root may change).
pub(super) fn rotate_left(nodes: &mut [Node], mut root: usize, p: usize) -> usize {
    let Some(r) = nodes[p].right else {
        return root;
    };
    nodes[p].right = nodes[r].left;
    if let Some(rl) = nodes[p].right {
        nodes[rl].parent = Some(p);
    }
    let pp = nodes[p].parent;
    nodes[r].parent = pp;
    match pp {
        None => {
            root = r;
            nodes[root].red = false;
        }
        Some(pp) => {
            if nodes[pp].left == Some(p) {
                nodes[pp].left = Some(r);
            } else {
                nodes[pp].right = Some(r);
            }
        }
    }
    nodes[r].left = Some(p);
    nodes[p].parent = Some(r);
    root
}

/// `TreeNode.rotateRight` (root may change).
pub(super) fn rotate_right(nodes: &mut [Node], mut root: usize, p: usize) -> usize {
    let Some(l) = nodes[p].left else {
        return root;
    };
    nodes[p].left = nodes[l].right;
    if let Some(lr) = nodes[p].left {
        nodes[lr].parent = Some(p);
    }
    let pp = nodes[p].parent;
    nodes[l].parent = pp;
    match pp {
        None => {
            root = l;
            nodes[root].red = false;
        }
        Some(pp) => {
            if nodes[pp].right == Some(p) {
                nodes[pp].right = Some(l);
            } else {
                nodes[pp].left = Some(l);
            }
        }
    }
    nodes[l].right = Some(p);
    nodes[p].parent = Some(l);
    root
}

/// `TreeNode.balanceInsertion` (CLR insert fix-up).
#[allow(
    clippy::cognitive_complexity,
    reason = "direct transcription of JDK TreeNode.balanceInsertion (CLR insertion fix-up)"
)]
pub(super) fn balance_insertion(nodes: &mut [Node], mut root: usize, mut x: usize) -> usize {
    nodes[x].red = true;
    loop {
        let Some(xp) = nodes[x].parent else {
            nodes[x].red = false;
            return x;
        };
        let Some(xpp) = nodes[xp].parent else {
            return root;
        };
        if !nodes[xp].red {
            return root;
        }
        if nodes[xpp].left == Some(xp) {
            if nodes[xpp].right.is_some_and(|u| nodes[u].red) {
                if let Some(u) = nodes[xpp].right {
                    nodes[u].red = false;
                }
                nodes[xp].red = false;
                nodes[xpp].red = true;
                x = xpp;
                continue;
            }
            let (mut xparent, mut xgrand) = (Some(xp), Some(xpp));
            if nodes[xp].right == Some(x) {
                root = rotate_left(nodes, root, xp);
                x = xp;
                xparent = nodes[x].parent;
                xgrand = xparent.and_then(|p| nodes[p].parent);
            }
            balance_insert_tail(nodes, &mut root, xparent, xgrand, false);
        } else {
            if nodes[xpp].left.is_some_and(|u| nodes[u].red) {
                if let Some(u) = nodes[xpp].left {
                    nodes[u].red = false;
                }
                nodes[xp].red = false;
                nodes[xpp].red = true;
                x = xpp;
                continue;
            }
            let (mut xparent, mut xgrand) = (Some(xp), Some(xpp));
            if nodes[xp].left == Some(x) {
                root = rotate_right(nodes, root, xp);
                x = xp;
                xparent = nodes[x].parent;
                xgrand = xparent.and_then(|p| nodes[p].parent);
            }
            balance_insert_tail(nodes, &mut root, xparent, xgrand, true);
        }
    }
}

/// Shared tail of both `balanceInsertion` arms.
fn balance_insert_tail(
    nodes: &mut [Node],
    root: &mut usize,
    xp: Option<usize>,
    xpp: Option<usize>,
    mirror: bool,
) {
    if let Some(xp) = xp {
        nodes[xp].red = false;
        if let Some(xpp) = xpp {
            nodes[xpp].red = true;
            *root = if mirror {
                rotate_left(nodes, *root, xpp)
            } else {
                rotate_right(nodes, *root, xpp)
            };
        }
    }
}

/// `TreeNode.treeify`: build the red-black tree over the nodes
/// linked from `head` (each inserted in linked order), then
/// move the root to the front of the linked list.
pub(super) fn treeify_tree(
    nodes: &mut [Node],
    bins: &mut [Option<usize>],
    cap: usize,
    head: usize,
) {
    nodes[head].left = None;
    nodes[head].right = None;
    nodes[head].parent = None;
    nodes[head].red = false;
    let mut root = head;
    let mut cur = nodes[head].next;
    while let Some(x) = cur {
        let next = nodes[x].next;
        nodes[x].left = None;
        nodes[x].right = None;
        let mut p = root;
        loop {
            let dir = tree_dir(nodes[x].key.as_deref(), nodes[x].hash, &nodes[p]);
            let xp = p;
            let child = if dir <= 0 {
                nodes[p].left
            } else {
                nodes[p].right
            };
            if let Some(c) = child {
                p = c;
            } else {
                nodes[x].parent = Some(xp);
                if dir <= 0 {
                    nodes[xp].left = Some(x);
                } else {
                    nodes[xp].right = Some(x);
                }
                root = balance_insertion(nodes, root, x);
                break;
            }
        }
        cur = next;
    }
    move_root_to_front(nodes, bins, cap, root);
}

/// `TreeNode.untreeify`: nodes from `head` become a plain bin
/// in the same order.
pub(super) fn untreeify(nodes: &mut [Node], head: usize) -> usize {
    let mut cur = Some(head);
    while let Some(q) = cur {
        let next = nodes[q].next;
        nodes[q].tree = false;
        nodes[q].prev = None;
        nodes[q].parent = None;
        nodes[q].left = None;
        nodes[q].right = None;
        nodes[q].red = false;
        cur = next;
    }
    head
}

/// Plain-bin lo/hi split on resize: relative order preserved
/// per side, tails null-terminated.
pub(super) fn split_plain(
    nodes: &mut [Node],
    new_bins: &mut [Option<usize>],
    head: usize,
    index: usize,
    old_cap: usize,
) {
    let (mut lo_head, mut lo_tail, mut hi_head, mut hi_tail): Quad = (None, None, None, None);
    let mut cur = Some(head);
    while let Some(c) = cur {
        let next = nodes[c].next;
        if (nodes[c].hash as u32 as usize) & old_cap == 0 {
            if lo_tail.is_none() {
                lo_head = Some(c);
            } else if let Some(t) = lo_tail {
                nodes[t].next = Some(c);
            }
            lo_tail = Some(c);
        } else {
            if hi_tail.is_none() {
                hi_head = Some(c);
            } else if let Some(t) = hi_tail {
                nodes[t].next = Some(c);
            }
            hi_tail = Some(c);
        }
        cur = next;
    }
    if let Some(t) = lo_tail {
        nodes[t].next = None;
        new_bins[index] = lo_head;
    }
    if let Some(t) = hi_tail {
        nodes[t].next = None;
        new_bins[index + old_cap] = hi_head;
    }
}

/// `TreeNode.split`: relink a tree bin into lo/hi lists by the
/// resize bit, preserving linked order; each side untreeifies
/// at `<= UNTREEIFY_THRESHOLD`, otherwise (when the other side
/// is non-empty) it re-treeifies in the new table.
pub(super) fn split_bin(
    nodes: &mut [Node],
    new_bins: &mut [Option<usize>],
    new_cap: usize,
    head: usize,
    index: usize,
    bit: usize,
) {
    let (mut lo_head, mut lo_tail, mut hi_head, mut hi_tail): Quad = (None, None, None, None);
    let (mut lc, mut hc) = (0usize, 0usize);
    let mut cur = Some(head);
    while let Some(e) = cur {
        let next = nodes[e].next;
        nodes[e].next = None;
        if (nodes[e].hash as u32 as usize) & bit == 0 {
            nodes[e].prev = lo_tail;
            if lo_tail.is_none() {
                lo_head = Some(e);
            } else if let Some(t) = lo_tail {
                nodes[t].next = Some(e);
            }
            lo_tail = Some(e);
            lc += 1;
        } else {
            nodes[e].prev = hi_tail;
            if hi_tail.is_none() {
                hi_head = Some(e);
            } else if let Some(t) = hi_tail {
                nodes[t].next = Some(e);
            }
            hi_tail = Some(e);
            hc += 1;
        }
        cur = next;
    }
    if let Some(lo_head) = lo_head {
        if lc <= UNTREEIFY_THRESHOLD {
            new_bins[index] = Some(untreeify(nodes, lo_head));
        } else {
            new_bins[index] = Some(lo_head);
            if hi_head.is_some() {
                treeify_tree(nodes, new_bins, new_cap, lo_head);
            }
        }
    }
    if let Some(hi_head) = hi_head {
        if hc <= UNTREEIFY_THRESHOLD {
            new_bins[index + bit] = Some(untreeify(nodes, hi_head));
        } else {
            new_bins[index + bit] = Some(hi_head);
            if lo_head.is_some() {
                treeify_tree(nodes, new_bins, new_cap, hi_head);
            }
        }
    }
}
