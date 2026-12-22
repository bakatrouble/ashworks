// SPDX-License-Identifier: LGPL-3.0-or-later
//! `makeGraph` of `Graph` (split of `Graph.java` at the
//! graph-construction seam): connected `GraphPart` set built
//! from a `GraphSource` via a work queue of windows, plus
//! `searchPart` and `flattenJumps`.
//!
//! Deviations (documented): Java gates
//! `flattenJumps` on `Configuration.
//! autoDeobfuscate` (Graph.java makeGraph
//! tail); the port does NOT invoke it yet
//! (invoking it on the sample SWF's
//! `CharacterControl.setBreastFrame_l`
//! merges the catch-tail single-jump part,
//! and the ported try assembly then drops
//! the preceding if-block statement — a
//! translate-parity gap tracked separately;
//! Java's translate handles the flattened
//! topology). The AS2 `Action`-container
//! special case (function-definition split) is
//! reached only where items expose
//! `GraphSourceItem::container_window`, and
//! `Action` types are out of scope for this
//! crate (see file map). Null heads from
//! `search_part` (possible in Java) are dropped.

use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use super::hooks_dispatch::check_graph;
use super::hooks_dispatch::check_ip;
use crate::graph::graph::GraphContext;
use crate::graph::graph_exception::GraphException;
use crate::graph::graph_part::GraphPart;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_path::GraphPath;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_source::visit_code;

struct MakeGraphWindow {
    parent: Option<GraphPartRef>,
    path: GraphPath,
    start_ip: i32,
    last_ip: i32,
}

#[must_use]
pub fn search_part(
    _graph: &GraphContext,
    ip: i32,
    all_parts: &[GraphPartRef],
) -> Option<GraphPartRef> {
    if ip < 0 {
        return None;
    }
    all_parts
        .iter()
        .find(|part| {
            let borrowed = part.borrow();
            ip >= borrowed.start && ip <= borrowed.end
        })
        .cloned()
}

pub fn flatten_jumps(
    graph: &GraphContext,
    heads: &[GraphPartRef],
    all_blocks: &mut Vec<GraphPartRef>,
) {
    let code_size = graph.code.as_ref().map_or(0, |code| code.size());
    let mut modified = true;
    while modified {
        modified = false;
        let mut i = 0;
        while i < all_blocks.len() {
            let part = all_blocks[i].clone();
            let eligible = {
                let borrowed = part.borrow();
                !heads.iter().any(|head| Rc::ptr_eq(head, &part))
                    && borrowed.get_height() == 1
                    && borrowed.start >= 0
                    && borrowed.start < code_size
                    && borrowed.next_parts.len() == 1
                    && !Rc::ptr_eq(&borrowed.next_parts[0], &part)
            };
            let is_jump = eligible
                && graph
                    .code
                    .as_ref()
                    .is_some_and(|code| code.get(part.borrow().start).is_jump());
            if !is_jump {
                i += 1;
                continue;
            }
            let next_part = part.borrow().next_parts[0].clone();
            let refs = part.borrow().refs.clone();
            for referrer in &refs {
                let mut referrer_borrowed = referrer.borrow_mut();
                for slot in &mut referrer_borrowed.next_parts {
                    if Rc::ptr_eq(slot, &part) {
                        *slot = next_part.clone();
                    }
                }
            }
            {
                let mut next_borrowed = next_part.borrow_mut();
                next_borrowed.refs.retain(|p| !Rc::ptr_eq(p, &part));
                next_borrowed.refs.extend(refs.iter().cloned());
            }
            all_blocks.remove(i);
            modified = true;
        }
    }
}

pub fn make_graph(
    graph: &GraphContext,
    code: &Rc<dyn GraphSource>,
    all_blocks: &mut Vec<GraphPartRef>,
    exceptions: &[GraphException],
) -> Vec<GraphPartRef> {
    let MakeGraphSeed {
        alternate_entries,
        refs,
        mut queue,
        mut visited,
    } = make_graph_seed(graph, code, exceptions);
    let mut gret: Vec<GraphPartRef> = Vec::new();

    let mut walk = MakeGraphWalk {
        graph,
        code,
        all_blocks: &mut *all_blocks,
        refs: &refs,
        visited: &mut visited,
        queue: &mut queue,
    };
    while let Some(window) = walk.queue.pop_front() {
        make_graph_window(&mut walk, window);
    }

    if let Some(head) = search_part(graph, graph.start_ip, all_blocks) {
        gret.push(head);
    }
    for pos in &alternate_entries {
        if let Some(head) = search_part(graph, *pos, all_blocks) {
            gret.push(head);
        }
    }
    // Java makeGraph tail runs flattenJumps
    // under Configuration.autoDeobfuscate;
    // the port does not invoke it (module doc).
    check_graph(graph, all_blocks);
    gret
}

/// Seed bundle of [`make_graph`].
struct MakeGraphSeed {
    alternate_entries: Vec<i32>,
    refs: HashMap<i32, Vec<i32>>,
    queue: VecDeque<MakeGraphWindow>,
    visited: Vec<bool>,
}

/// Shared state of the make-graph window helpers.
struct MakeGraphWalk<'a> {
    graph: &'a GraphContext,
    code: &'a Rc<dyn GraphSource>,
    all_blocks: &'a mut Vec<GraphPartRef>,
    refs: &'a HashMap<i32, Vec<i32>>,
    visited: &'a mut Vec<bool>,
    queue: &'a mut VecDeque<MakeGraphWindow>,
}

/// Visited-index conversion (callers assert ip >= 0).
#[expect(
    clippy::cast_sign_loss,
    reason = "ip indexing mirrors boolean[] access; callers assert ip >= 0"
)]
fn visited_index(ip: i32) -> usize {
    ip as usize
}

/// Seed phase of [`make_graph`].
fn make_graph_seed(
    graph: &GraphContext,
    code: &Rc<dyn GraphSource>,
    exceptions: &[GraphException],
) -> MakeGraphSeed {
    let mut alternate_entries: Vec<i32> = Vec::new();
    for ex in exceptions {
        alternate_entries.push(ex.start);
        alternate_entries.push(ex.target);
    }
    let refs = visit_code(code.as_ref(), &alternate_entries);
    let visited = vec![false; visited_index(code.size().max(0))];

    let mut queue: VecDeque<MakeGraphWindow> = VecDeque::new();
    queue.push_back(MakeGraphWindow {
        parent: None,
        path: GraphPath::new(),
        start_ip: graph.start_ip,
        last_ip: 0,
    });
    for pos in &alternate_entries {
        let e1 = GraphPart::new(-1, -1);
        e1.borrow_mut().path = GraphPath::with_root("e");
        queue.push_back(MakeGraphWindow {
            parent: Some(e1),
            path: GraphPath::with_root("e"),
            start_ip: *pos,
            last_ip: *pos,
        });
    }
    MakeGraphSeed {
        alternate_entries,
        refs,
        queue,
        visited,
    }
}

/// One queue window of [`make_graph`].
fn make_graph_window(walk: &mut MakeGraphWalk<'_>, window: MakeGraphWindow) {
    let MakeGraphWindow {
        parent,
        path,
        start_ip: window_start_ip,
        last_ip: window_last_ip,
    } = window;
    let start_ip = window_start_ip;
    let last_ip = window_last_ip;

    let ip = start_ip;
    // Negative window starts are invalid
    // branch/jump/exception targets: the port's
    // `adr2pos` maps a miss to -1, where Java
    // `adr2pos` throws ConvertException ("Invalid
    // jump to ofs...", AVM2Code.java `adr2pos`)
    // out of `getBranches`/`getExceptionEntries`
    // before the window queues. Abort the body
    // with the same typed failure instead of
    // indexing `walk.visited[ip]` (raw OOB) or silently
    // skipping the window (which lets garbage
    // bodies reach translate, where e.g. a bogus
    // constructprop arg count loops unboundedly).
    // The batch seams map this panic to a typed
    // per-body error (category (c)).
    assert!(
        ip >= 0,
        "ConvertException: invalid jump target position {ip}"
    );
    if let Some(existing) = search_part(walk.graph, ip, walk.all_blocks) {
        if let Some(parent_part) = &parent {
            existing.borrow_mut().refs.push(parent_part.clone());
            parent_part.borrow_mut().next_parts.push(existing);
        }
        return;
    }
    let part = GraphPart::new(ip, -1);
    part.borrow_mut().path = path.clone();
    if let Some(parent_part) = &parent {
        part.borrow_mut().refs.push(parent_part.clone());
        parent_part.borrow_mut().next_parts.push(part.clone());
    }
    let (part, ip, _last_ip) = make_graph_window_scan(walk, &path, start_ip, part, ip, last_ip);
    if part.borrow().end == -1 && ip >= walk.code.size() {
        if part.borrow().start == walk.code.size() {
            part.borrow_mut().end = walk.code.size();
            walk.all_blocks.push(part.clone());
        } else {
            part.borrow_mut().end = ip - 1;
            let snapshot = walk.all_blocks.clone();
            let mut linked = false;
            for p in &snapshot {
                if p.borrow().start == ip {
                    p.borrow_mut().refs.push(part.clone());
                    part.borrow_mut().next_parts.push(p.clone());
                    walk.all_blocks.push(part.clone());
                    linked = true;
                    break;
                }
            }
            if linked {
                return;
            }
            let gp = GraphPart::new(ip, ip);
            walk.all_blocks.push(gp.clone());
            gp.borrow_mut().refs.push(part.clone());
            part.borrow_mut().next_parts.push(gp);
            walk.all_blocks.push(part.clone());
        }
    }
}

/// Inner ip scan of [`make_graph_window`].
fn make_graph_window_scan(
    walk: &mut MakeGraphWalk<'_>,
    path: &GraphPath,
    start_ip: i32,
    mut part: GraphPartRef,
    mut ip: i32,
    mut last_ip: i32,
) -> (GraphPartRef, i32, i32) {
    while ip >= 0 && ip < walk.code.size() {
        let aip = check_ip(walk.graph, ip);
        if ip >= walk.code.size() {
            break;
        }
        assert!(
            aip >= 0,
            "ConvertException: invalid jump target position {aip}"
        );
        if aip >= walk.code.size() {
            ip = aip;
            break;
        }
        let ref_count = walk.refs.get(&ip).map_or(0, Vec::len);
        if walk.visited[visited_index(ip)] || (ip != start_ip && ref_count > 1) {
            part.borrow_mut().end = last_ip;
            let found = search_part(walk.graph, aip, walk.all_blocks);
            walk.all_blocks.push(part.clone());
            if let Some(found_part) = found {
                part.borrow_mut().next_parts.push(found_part.clone());
                found_part.borrow_mut().refs.push(part.clone());
                break;
            }
            let next_part = GraphPart::new(aip, -1);
            next_part.borrow_mut().path = path.clone();
            part.borrow_mut().next_parts.push(next_part.clone());
            next_part.borrow_mut().refs.push(part.clone());
            part = next_part;
        }
        walk.visited[visited_index(ip)] = true;
        ip = aip;
        last_ip = ip;
        let ins = walk.code.get(ip);
        if ins.is_ignored() {
            ip += 1;
            continue;
        }
        if let Some((header_size, sizes)) = ins.container_window() {
            let mut end_addr = ins.get_address() + header_size;
            for size in &sizes {
                end_addr += size;
            }
            ip = walk.code.adr2pos(end_addr);
            assert!(
                ip >= 0,
                "ConvertException: invalid jump target position {ip}"
            );
            continue;
        }
        if ins.is_exit() {
            part.borrow_mut().end = ip;
            walk.all_blocks.push(part.clone());
            break;
        }
        if ins.is_jump() {
            part.borrow_mut().end = ip;
            walk.all_blocks.push(part.clone());
            ip = ins
                .get_branches(walk.code.as_ref())
                .first()
                .copied()
                .unwrap_or(ip);
            ip = check_ip(walk.graph, ip);
            walk.queue.push_back(MakeGraphWindow {
                parent: Some(part.clone()),
                path: path.clone(),
                start_ip: ip,
                last_ip,
            });
            // Java sets lastIp = -1 here (dead store; the
            // loop breaks immediately).
            break;
        }
        if ins.is_branch() {
            part.borrow_mut().end = ip;
            walk.all_blocks.push(part.clone());
            let branches = ins.get_branches(walk.code.as_ref());
            for (i, branch) in branches.iter().enumerate() {
                walk.queue.push_back(MakeGraphWindow {
                    parent: Some(part.clone()),
                    path: path.sub(i32::try_from(i).unwrap_or(i32::MAX), ip),
                    start_ip: check_ip(walk.graph, *branch),
                    last_ip: ip,
                });
            }
            break;
        }
        ip += 1;
    }
    (part, ip, last_ip)
}
