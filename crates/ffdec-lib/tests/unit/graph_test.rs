// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Graph` core (`makeGraph`, `searchPart`,
//! populate/deepCopy/reset), `GraphPart.leadsTo` reachability,
//! `getCommonPart`/`getMostCommonPart`, and `VisitedGraphParts`,
//! over a stub `GraphSource` with position==address addressing.

use std::collections::HashSet;
use std::rc::Rc;

use ffdec_lib::flash::base_local_data::{BaseLocalData, BaseLocalDataBase};
use ffdec_lib::graph::graph::GraphContext;
use ffdec_lib::graph::graph::common_part::get_most_common_part;
use ffdec_lib::graph::graph::make_graph::make_graph;
use ffdec_lib::graph::graph::make_graph::search_part;
use ffdec_lib::graph::graph::new_graph_context;
use ffdec_lib::graph::graph::populate::{deep_copy, populate_parts, reset_graph};
use ffdec_lib::graph::graph::reachability::get_common_part;
use ffdec_lib::graph::graph_part::GraphPart;
use ffdec_lib::graph::graph_part::GraphPartRef;
use ffdec_lib::graph::graph_part::reachability::{LeadsToArgs, leads_to};
use ffdec_lib::graph::graph_part::visited::VisitedGraphParts;
use ffdec_lib::graph::graph_part_change_exception::GraphPartChangeException;
use ffdec_lib::graph::graph_source::GraphSource;
use ffdec_lib::graph::graph_source_item::GraphSourceItem;
use ffdec_lib::graph::item_arena::ItemId;
use ffdec_lib::graph::item_arena::SourceId;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::model::true_item::TrueItem;
use ffdec_lib::graph::translate_stack::TranslateStack;
use ffdec_lib::graph::unit_arena::alloc_source_current;

/// Stub instruction with configurable control-flow kind.
#[derive(Debug, Clone, Default)]
pub(crate) struct StubInsn {
    jump: bool,
    branch_targets: Vec<i32>,
    exit: bool,
    ignored: bool,
}

impl StubInsn {
    pub(crate) fn nop() -> Self {
        Self::default()
    }
    pub(crate) fn exit() -> Self {
        Self {
            exit: true,
            ..Self::default()
        }
    }
    pub(crate) fn branch(targets: Vec<i32>) -> Self {
        Self {
            branch_targets: targets,
            ..Self::default()
        }
    }
    pub(crate) fn jump_to(target: i32) -> Self {
        Self {
            jump: true,
            branch_targets: vec![target],
            ..Self::default()
        }
    }
}

impl GraphSourceItem for StubInsn {
    fn source_as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn translate(
        &self,
        _local_data: &mut dyn BaseLocalData,
        _stack: &mut TranslateStack,
        _output: &mut Vec<ItemId>,
        _static_operation: i32,
        _path: &str,
    ) {
    }
    fn get_stack_pop_count(&self, _local_data: &dyn BaseLocalData, _stack: &TranslateStack) -> i32 {
        0
    }
    fn get_stack_push_count(
        &self,
        _local_data: &dyn BaseLocalData,
        _stack: &TranslateStack,
    ) -> i32 {
        0
    }
    fn get_file_offset(&self) -> i64 {
        0
    }
    fn is_jump(&self) -> bool {
        self.jump
    }
    fn is_branch(&self) -> bool {
        !self.branch_targets.is_empty() && !self.jump
    }
    fn is_exit(&self) -> bool {
        self.exit
    }
    fn get_address(&self) -> i64 {
        0
    }
    fn get_line_offset(&self) -> i64 {
        0
    }
    fn get_branches(&self, _code: &dyn GraphSource) -> Vec<i32> {
        self.branch_targets.clone()
    }
    fn is_ignored(&self) -> bool {
        self.ignored
    }
    fn set_ignored(&self, _ignored: bool, _pos: i32) {}
    fn is_deobfuscate_pop(&self) -> bool {
        false
    }
    fn get_line(&self) -> i32 {
        0
    }
    fn get_file(&self) -> String {
        String::new()
    }
    fn get_bytes_length(&self) -> i32 {
        1
    }
    fn get_virtual_address(&self) -> i64 {
        0
    }
    fn set_virtual_address(&self, _virtual_address: i64) {}
}

/// Stub code source: position == address.
#[derive(Debug)]
pub(crate) struct StubCode {
    insns: Vec<StubInsn>,
    start_ip: i32,
    push_true: bool,
    emit_true: bool,
}

impl StubCode {
    pub(crate) fn rc(insns: Vec<StubInsn>) -> Rc<dyn GraphSource> {
        Rc::new(Self {
            insns,
            start_ip: 0,
            push_true: false,
            emit_true: false,
        })
    }

    pub(crate) fn rc_pushing(insns: Vec<StubInsn>) -> Rc<dyn GraphSource> {
        Rc::new(Self {
            insns,
            start_ip: 0,
            push_true: true,
            emit_true: false,
        })
    }

    /// Like `rc`, but `translate_part` emits a `TrueItem` into
    /// the output per part (for printGraph body-content tests).
    pub(crate) fn rc_emitting(insns: Vec<StubInsn>) -> Rc<dyn GraphSource> {
        Rc::new(Self {
            insns,
            start_ip: 0,
            push_true: false,
            emit_true: true,
        })
    }
}

impl GraphSource for StubCode {
    fn start_ip(&self) -> i32 {
        self.start_ip
    }
    fn set_start_ip(&mut self, ip: i32) {
        self.start_ip = ip;
    }
    fn size(&self) -> i32 {
        i32::try_from(self.insns.len()).unwrap_or(i32::MAX)
    }
    fn get(&self, pos: i32) -> SourceId {
        alloc_source_current(Rc::new(
            self.insns[usize::try_from(pos).unwrap_or(0)].clone(),
        ))
    }
    fn is_empty(&self) -> bool {
        self.insns.is_empty()
    }
    fn get_important_addresses(&self) -> HashSet<i64> {
        HashSet::new()
    }
    fn ins_to_string(&self, pos: i32) -> String {
        format!("ins{pos}")
    }
    fn adr2pos(&self, adr: i64) -> i32 {
        i32::try_from(adr).unwrap_or(i32::MAX)
    }
    fn adr2pos_nearest(&self, adr: i64, _nearest: bool) -> i32 {
        self.adr2pos(adr)
    }
    fn pos2adr(&self, pos: i32) -> i64 {
        i64::from(pos)
    }
    fn translate_part(
        &self,
        output: &mut Vec<ItemId>,
        _graph: &GraphContext,
        _part: &GraphPartRef,
        _local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        stack: &mut TranslateStack,
        _start: i32,
        _end: i32,
        _static_operation: i32,
        _path: Option<&str>,
    ) -> Result<(), GraphPartChangeException> {
        if self.push_true {
            stack.push(alloc_current(Box::new(TrueItem::new(None, None, None))));
        }
        if self.emit_true {
            output.push(alloc_current(Box::new(TrueItem::new(None, None, None))));
        }
        Ok(())
    }
}

pub(crate) fn link(from: &GraphPartRef, successors: &[GraphPartRef]) {
    for successor in successors {
        from.borrow_mut().next_parts.push(successor.clone());
        successor.borrow_mut().refs.push(from.clone());
    }
}

#[test]
fn make_graph_linear() {
    let code = StubCode::rc(vec![StubInsn::nop(), StubInsn::nop(), StubInsn::exit()]);
    let graph = new_graph_context(None, Some(code.clone()), Vec::new(), 0);
    let mut all_blocks: Vec<GraphPartRef> = Vec::new();
    let heads = make_graph(&graph, &code, &mut all_blocks, &[]);
    assert_eq!(heads.len(), 1);
    assert_eq!(heads[0].borrow().start, 0);
    assert_eq!(heads[0].borrow().end, 2);
    assert_eq!(all_blocks.len(), 1);
}

#[test]
fn make_graph_branch_splits_parts() {
    let code = StubCode::rc(vec![
        StubInsn::branch(vec![1, 3]),
        StubInsn::nop(),
        StubInsn::exit(),
        StubInsn::nop(),
        StubInsn::exit(),
    ]);
    let graph = new_graph_context(None, Some(code.clone()), Vec::new(), 0);
    let mut all_blocks: Vec<GraphPartRef> = Vec::new();
    let heads = make_graph(&graph, &code, &mut all_blocks, &[]);
    assert_eq!(heads.len(), 1);
    let head = &heads[0];
    assert_eq!(head.borrow().start, 0);
    assert_eq!(head.borrow().end, 0);
    assert_eq!(head.borrow().next_parts.len(), 2);
    assert_eq!(all_blocks.len(), 3);
}

#[test]
fn make_graph_jump_links_target_part() {
    // 0: jump to 2; 1: exit (unreachable fallthrough); 2: exit.
    let code = StubCode::rc(vec![
        StubInsn::jump_to(2),
        StubInsn::exit(),
        StubInsn::exit(),
    ]);
    let graph = new_graph_context(None, Some(code.clone()), Vec::new(), 0);
    let mut all_blocks: Vec<GraphPartRef> = Vec::new();
    let heads = make_graph(&graph, &code, &mut all_blocks, &[]);
    assert_eq!(heads.len(), 1);
    assert_eq!(heads[0].borrow().next_parts.len(), 1);
    assert_eq!(heads[0].borrow().next_parts[0].borrow().start, 2);
}

#[test]
fn leads_to_and_common_parts() {
    // Code size must cover part starts (getReachableParts drops
    // successors starting at/after code.size()).
    let code = StubCode::rc(vec![
        StubInsn::nop(),
        StubInsn::nop(),
        StubInsn::nop(),
        StubInsn::nop(),
    ]);
    let mut graph = new_graph_context(None, Some(code.clone()), Vec::new(), 0);
    let ld = BaseLocalDataBase::new();

    let p0 = GraphPart::new(0, 0);
    let p1 = GraphPart::new(1, 1);
    let p2 = GraphPart::new(2, 2);
    let p3 = GraphPart::new(3, 3);
    link(&p0, &[p1.clone(), p2.clone()]);
    link(&p1, std::slice::from_ref(&p3));
    link(&p2, std::slice::from_ref(&p3));

    assert!(leads_to(LeadsToArgs {
        local_data: &ld,
        gr: &mut graph,
        code: code.as_ref(),
        from: &p0,
        part: &p3,
        loops: &[],
        throw_states: &[],
        first_can_be_loop_continue: true,
    }));
    assert!(!leads_to(LeadsToArgs {
        local_data: &ld,
        gr: &mut graph,
        code: code.as_ref(),
        from: &p3,
        part: &p0,
        loops: &[],
        throw_states: &[],
        first_can_be_loop_continue: true,
    }));
    assert!(!leads_to(LeadsToArgs {
        local_data: &ld,
        gr: &mut graph,
        code: code.as_ref(),
        from: &p1,
        part: &p2,
        loops: &[],
        throw_states: &[],
        first_can_be_loop_continue: true,
    }));

    let common = get_common_part(&mut graph, &ld, None, &[p1.clone(), p2.clone()], &[], &[]);
    assert!(common.is_some_and(|part| Rc::ptr_eq(&part, &p3)));

    let most = get_most_common_part(&mut graph, &ld, &[p1.clone(), p2.clone()], &[], &[], &[]);
    assert!(most.is_some_and(|part| Rc::ptr_eq(&part, &p3)));
}

#[test]
fn populate_deep_copy_and_reset() {
    let p0 = GraphPart::new(0, 0);
    let p1 = GraphPart::new(1, 1);
    let p2 = GraphPart::new(2, 2);
    link(&p0, std::slice::from_ref(&p1));
    link(&p1, std::slice::from_ref(&p2));

    let mut all: Vec<GraphPartRef> = Vec::new();
    populate_parts(&p0, &mut all);
    assert_eq!(all.len(), 3);

    let copy_root = deep_copy(&p0);
    assert!(!Rc::ptr_eq(&copy_root, &p0));
    assert_eq!(copy_root.borrow().start, 0);
    let copy_next = copy_root.borrow().next_parts[0].clone();
    assert_eq!(copy_next.borrow().start, 1);
    assert_eq!(copy_next.borrow().refs.len(), 1);
    assert!(Rc::ptr_eq(&copy_next.borrow().refs[0], &copy_root));

    let mut visited: Vec<GraphPartRef> = Vec::new();
    reset_graph(&p0, &mut visited);
    assert_eq!(visited.len(), 3);
    // p1 path gained one branch level (pos 0 at ip 1).
    assert_eq!(p1.borrow().path.branch_indices(), [0]);
    assert_eq!(p1.borrow().path.branch_ips(), [1]);
}

#[test]
fn visited_graph_parts_duplicate_starts_and_synthetic() {
    let mut visited = VisitedGraphParts::new(100);
    let a = GraphPart::new(5, 5);
    let b = GraphPart::new(5, 9);
    let c = GraphPart::new(5, 7);
    visited.add(&a);
    assert!(visited.contains(&a));
    assert!(!visited.contains(&b));
    visited.add(&b);
    assert!(visited.contains(&a));
    assert!(visited.contains(&b));
    assert!(!visited.contains(&c));

    let neg1 = GraphPart::new(-1, -1);
    let neg2 = GraphPart::new(-1, -1);
    let neg3 = GraphPart::new(-1, 5);
    visited.add(&neg1);
    assert!(visited.contains(&neg2));
    assert!(!visited.contains(&neg3));
}

#[test]
fn search_part_bounds() {
    let graph = new_graph_context(None, None, Vec::new(), 0);
    let p = GraphPart::new(2, 4);
    assert!(search_part(&graph, 3, std::slice::from_ref(&p)).is_some());
    assert!(search_part(&graph, 5, &[p]).is_none());
    let graph = new_graph_context(None, None, Vec::new(), 0);
    assert!(search_part(&graph, -1, &[]).is_none());
}
