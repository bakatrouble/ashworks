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

use std::collections::VecDeque;
use std::rc::Rc;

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

impl GraphContext {
    /// Searches for the part containing `ip` (Java `searchPart`).
    #[must_use]
    pub fn search_part(&self, ip: i32, all_parts: &[GraphPartRef]) -> Option<GraphPartRef> {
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

    /// Flattens single-instruction jump parts (Java private
    /// `flattenJumps`); NOT invoked from `make_graph`
    /// (see module doc deviation).
    pub fn flatten_jumps(&self, heads: &[GraphPartRef], all_blocks: &mut Vec<GraphPartRef>) {
        let code_size = self.code.as_ref().map_or(0, |code| code.size());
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
                    && self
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

    /// Makes the connected set of graph parts from `code`,
    /// appending every block to `all_blocks` (Java `makeGraph`).
    #[expect(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::cast_sign_loss,
        reason = "Java makeGraph kept whole (single queue pass); ip indexing mirrors Java boolean[] access"
    )]
    pub fn make_graph(
        &self,
        code: &Rc<dyn GraphSource>,
        all_blocks: &mut Vec<GraphPartRef>,
        exceptions: &[GraphException],
    ) -> Vec<GraphPartRef> {
        let mut alternate_entries: Vec<i32> = Vec::new();
        for ex in exceptions {
            alternate_entries.push(ex.start);
            alternate_entries.push(ex.target);
        }
        let refs = visit_code(code.as_ref(), &alternate_entries);
        let mut gret: Vec<GraphPartRef> = Vec::new();
        let mut visited = vec![false; code.size().max(0) as usize];

        let mut queue: VecDeque<MakeGraphWindow> = VecDeque::new();
        queue.push_back(MakeGraphWindow {
            parent: None,
            path: GraphPath::new(),
            start_ip: self.start_ip,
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

        'loopq: while let Some(window) = queue.pop_front() {
            let MakeGraphWindow {
                parent,
                path,
                start_ip: window_start_ip,
                last_ip: window_last_ip,
            } = window;
            let mut start_ip = window_start_ip;
            let mut last_ip = window_last_ip;

            let mut ip = start_ip;
            // Negative window starts are invalid
            // branch/jump/exception targets: the port's
            // `adr2pos` maps a miss to -1, where Java
            // `adr2pos` throws ConvertException ("Invalid
            // jump to ofs...", AVM2Code.java `adr2pos`)
            // out of `getBranches`/`getExceptionEntries`
            // before the window queues. Abort the body
            // with the same typed failure instead of
            // indexing `visited[ip]` (raw OOB) or silently
            // skipping the window (which lets garbage
            // bodies reach translate, where e.g. a bogus
            // constructprop arg count loops unboundedly).
            // The batch seams map this panic to a typed
            // per-body error (category (c)).
            assert!(
                ip >= 0,
                "ConvertException: invalid jump target position {ip}"
            );
            if let Some(existing) = self.search_part(ip, all_blocks) {
                if let Some(parent_part) = &parent {
                    existing.borrow_mut().refs.push(parent_part.clone());
                    parent_part.borrow_mut().next_parts.push(existing);
                }
                continue;
            }
            let mut part = GraphPart::new(ip, -1);
            part.borrow_mut().path = path.clone();
            if let Some(parent_part) = &parent {
                part.borrow_mut().refs.push(parent_part.clone());
                parent_part.borrow_mut().next_parts.push(part.clone());
            }
            while ip >= 0 && ip < code.size() {
                let aip = self.check_ip(ip);
                if ip >= code.size() {
                    break;
                }
                assert!(
                    aip >= 0,
                    "ConvertException: invalid jump target position {aip}"
                );
                if aip >= code.size() {
                    ip = aip;
                    break;
                }
                let ref_count = refs.get(&ip).map_or(0, Vec::len);
                if visited[ip as usize] || (ip != start_ip && ref_count > 1) {
                    part.borrow_mut().end = last_ip;
                    let found = self.search_part(aip, all_blocks);
                    all_blocks.push(part.clone());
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
                visited[ip as usize] = true;
                ip = aip;
                last_ip = ip;
                let ins = code.get(ip);
                if ins.is_ignored() {
                    ip += 1;
                    continue;
                }
                if let Some((header_size, sizes)) = ins.container_window() {
                    let mut end_addr = ins.get_address() + header_size;
                    for size in &sizes {
                        end_addr += size;
                    }
                    ip = code.adr2pos(end_addr);
                    assert!(
                        ip >= 0,
                        "ConvertException: invalid jump target position {ip}"
                    );
                    continue;
                }
                if ins.is_exit() {
                    part.borrow_mut().end = ip;
                    all_blocks.push(part.clone());
                    break;
                }
                if ins.is_jump() {
                    part.borrow_mut().end = ip;
                    all_blocks.push(part.clone());
                    ip = ins
                        .get_branches(code.as_ref())
                        .first()
                        .copied()
                        .unwrap_or(ip);
                    ip = self.check_ip(ip);
                    queue.push_back(MakeGraphWindow {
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
                    all_blocks.push(part.clone());
                    let branches = ins.get_branches(code.as_ref());
                    for (i, branch) in branches.iter().enumerate() {
                        queue.push_back(MakeGraphWindow {
                            parent: Some(part.clone()),
                            path: path.sub(i32::try_from(i).unwrap_or(i32::MAX), ip),
                            start_ip: self.check_ip(*branch),
                            last_ip: ip,
                        });
                    }
                    break;
                }
                ip += 1;
            }
            if part.borrow().end == -1 && ip >= code.size() {
                if part.borrow().start == code.size() {
                    part.borrow_mut().end = code.size();
                    all_blocks.push(part.clone());
                } else {
                    part.borrow_mut().end = ip - 1;
                    let snapshot = all_blocks.clone();
                    let mut linked = false;
                    for p in &snapshot {
                        if p.borrow().start == ip {
                            p.borrow_mut().refs.push(part.clone());
                            part.borrow_mut().next_parts.push(p.clone());
                            all_blocks.push(part.clone());
                            linked = true;
                            break;
                        }
                    }
                    if linked {
                        continue 'loopq;
                    }
                    let gp = GraphPart::new(ip, ip);
                    all_blocks.push(gp.clone());
                    gp.borrow_mut().refs.push(part.clone());
                    part.borrow_mut().next_parts.push(gp);
                    all_blocks.push(part.clone());
                }
            }
            let _ = &mut start_ip;
        }

        if let Some(head) = self.search_part(self.start_ip, all_blocks) {
            gret.push(head);
        }
        for pos in &alternate_entries {
            if let Some(head) = self.search_part(*pos, all_blocks) {
                gret.push(head);
            }
        }
        // Java makeGraph tail runs flattenJumps
        // under Configuration.autoDeobfuscate;
        // the port does not invoke it (module doc).
        self.check_graph(all_blocks);
        gret
    }
}
