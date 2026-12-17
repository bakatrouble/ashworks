// SPDX-License-Identifier: LGPL-3.0-or-later
//! Foundation-type tests (GraphPath, DottedChain, GraphPart,
//! walkers, exceptions) with expectations taken from the Java
//! sources named in each test.

use ffdec_lib::graph::basic_prev_next_walker::BasicPrevNextWalker;
use ffdec_lib::graph::compilation_exception::CompilationException;
use ffdec_lib::graph::dotted_chain::DottedChain;
use ffdec_lib::graph::graph_part::{GraphPart, part_eq};
use ffdec_lib::graph::graph_part_edge::GraphPartEdge;
use ffdec_lib::graph::graph_path::GraphPath;
use ffdec_lib::graph::prev_next_walker::PrevNextWalker;
use ffdec_lib::graph::throw_prev_next_walker::ThrowPrevNextWalker;
use ffdec_lib::graph::throw_state::ThrowState;

#[test]
fn graph_path_sub_parent_starts_with() {
    // Java GraphPath: sub() appends ip:index; parent(len) truncates.
    let root = GraphPath::with_root("main");
    let child = root.sub(1, 10).sub(0, 20);
    assert_eq!(child.to_string(), "main/10:1/20:0");
    assert_eq!(child.len(), 2);
    assert_eq!(child.get(0), 1);
    assert_eq!(child.get_key(1), 20);
    assert!(child.starts_with(&root));
    assert!(child.starts_with(&root.sub(1, 10)));
    assert!(!child.starts_with(&root.sub(0, 10)));
    assert_eq!(child.parent(1).to_string(), "main/10:1");
    assert_eq!(child.parent(0), root);
}

#[test]
fn graph_path_equality() {
    let a = GraphPath::from_branches(&[1, 2], &[0, 1]);
    let b = GraphPath::from_branches(&[1, 2], &[0, 1]);
    let c = GraphPath::from_branches(&[1, 2], &[0, 0]);
    assert_eq!(a, b);
    assert_ne!(a, c);
}

#[test]
fn dotted_chain_parse_with_suffix() {
    // Java NAME_PATTERN .*#[0-9]+$ : suffix split at last '#'.
    let chain = DottedChain::parse_with_suffix(Some("com.example.Foo#2"));
    assert_eq!(chain.len(), 3);
    assert_eq!(chain.get(2), "Foo");
    assert_eq!(chain.get_namespace_suffix(2), "#2");
    assert_eq!(chain.get_last_namespace_suffix(), "#2");
    assert_eq!(chain.to_raw_string(), "com.example.Foo#2");
    assert_eq!(chain.get_without_last().to_raw_string(), "com.example");
    assert_eq!(chain.get_last(), "Foo");
}

#[test]
fn dotted_chain_parse_no_suffix_and_null() {
    // Java parseNoSuffix(null) = EMPTY, "" = TOPLEVEL.
    assert!(DottedChain::parse_no_suffix(None).is_top_level());
    assert!(DottedChain::parse_no_suffix(Some("")).is_top_level());
    let chain = DottedChain::parse_no_suffix(Some("a.b#9"));
    // No suffix splitting: part kept whole.
    assert_eq!(chain.get(1), "b#9");
    assert_eq!(chain.get_namespace_suffix(1), "");
}

#[test]
fn dotted_chain_add_pre_add_attribute() {
    let chain = DottedChain::parse_no_suffix(Some("b.c"));
    let added = chain.add(true, "d", "#1");
    assert_eq!(added.to_raw_string(), "b.c.@d#1");
    assert!(added.is_last_attribute());
    assert!(added.is_attribute(2));
    let pre = chain.pre_add(false, "a", "");
    assert_eq!(pre.to_raw_string(), "a.b.c");
    let with_suffix = chain.add_with_suffix(Some("d#3"));
    assert_eq!(with_suffix.to_raw_string(), "b.c.d#3");
    assert_eq!(
        DottedChain::add_with_suffix(&chain, None),
        chain,
        "Java addWithSuffix(null) returns a copy of this"
    );
}

#[test]
fn dotted_chain_constants_and_compare() {
    assert_eq!(DottedChain::boolean().to_raw_string(), "Boolean");
    assert_eq!(DottedChain::unbounded().to_raw_string(), "*");
    assert_eq!(DottedChain::empty().to_raw_string(), "");
    let a = DottedChain::parse_no_suffix(Some("a.b"));
    let b = DottedChain::parse_no_suffix(Some("a.c"));
    assert_eq!(a.compare_to(&b), std::cmp::Ordering::Less);
    assert_eq!(a.sub_chain(1).to_raw_string(), "a");
    assert_eq!(a.to_list(), ["a", "b"]);
}

#[test]
fn graph_part_string_and_equality() {
    // Java toString: 1-based "start-end", negative wrapped in parens,
    // end<start uses "<-> ".
    assert_eq!(GraphPart::new(0, 2).borrow().to_string(), "1-3");
    assert_eq!(GraphPart::new(-2, -1).borrow().to_string(), "(-1)-0");
    assert_eq!(GraphPart::new(5, 2).borrow().to_string(), "<-> 6-3");
    let part = GraphPart::new(1, 3);
    assert!(part.borrow().contains_ip(2));
    assert!(!part.borrow().contains_ip(4));
    assert_eq!(part.borrow().get_height(), 3);
    assert_eq!(part.borrow().get_pos_at(2), 3);
    assert!(part_eq(&part, &GraphPart::new(1, 3)));
    assert!(!part_eq(&part, &GraphPart::new(1, 4)));
    assert_eq!(part.borrow().hash_code(), 83 * 3 + 1);
}

#[test]
fn graph_part_edge_key_and_string() {
    let from = GraphPart::new(0, 1);
    let to = GraphPart::new(2, 3);
    let edge = GraphPartEdge::new(from.clone(), to.clone());
    assert_eq!(edge.to_string(), "1-2 -> 3-4");
    assert!(edge.edge_eq(&GraphPartEdge::new(
        GraphPart::new(0, 1),
        GraphPart::new(2, 3)
    )));
    assert!(!edge.edge_eq(&GraphPartEdge::new(from, GraphPart::new(2, 4))));
}

#[test]
fn basic_walker_uses_refs_and_next_parts() {
    let a = GraphPart::new(0, 0);
    let b = GraphPart::new(1, 1);
    b.borrow_mut().refs.push(a.clone());
    a.borrow_mut().next_parts.push(b.clone());
    let walker = BasicPrevNextWalker;
    assert!(part_eq(&walker.get_prev(&b)[0], &a));
    assert!(part_eq(&walker.get_next(&a)[0], &b));
}

#[test]
fn throw_walker_adds_throw_edges_and_filters_negative_prev() {
    let a = GraphPart::new(0, 0);
    let handler = GraphPart::new(5, 6);
    let ghost = GraphPart::new(-3, -1);
    handler.borrow_mut().refs.push(ghost);
    let mut state = ThrowState::new(7);
    state.add_throwing_part(a.clone());
    state.target_part = Some(handler.clone());
    let walker = ThrowPrevNextWalker::new(&[state]);
    // getNext(throwing) includes target; getPrev(handler) includes
    // throwing part and drops negative-start refs (Java loop).
    assert!(walker.get_next(&a).iter().any(|p| part_eq(p, &handler)));
    let prev = walker.get_prev(&handler);
    assert!(prev.iter().any(|p| part_eq(p, &a)));
    assert!(prev.iter().all(|p| p.borrow().start >= 0));
}

#[test]
fn compilation_exception_message() {
    // Java: super("Compilation error on line " + line + ": " + message)
    let ex = CompilationException::new("bad opcode", 42);
    assert_eq!(ex.to_string(), "Compilation error on line 42: bad opcode");
    assert_eq!(ex.line, 42);
    assert_eq!(ex.text, "bad opcode");
}
