//! Utilconf collections-probe graph adaptations:
//! `flex2.compiler.util.graph.Algorithms.topologicalSort`
//! (`Algorithms.java:48-94` — indegree-zero queue seeded by
//! `Vertex.id` insertion order, each visit decrementing successors)
//! and `DependencyGraph.dependencyExists` missing-vertex semantics
//! (`DependencyGraph.java:129-148`) through `link_console`
//! (`ConsoleApplication` graph construction).
//!
//! Already covered in `linker_fidelity.rs`/`link_basic.rs` and not
//! re-tested: cycle truncation, duplicate-path last-wins, and
//! main-last export. The `Graph`/`Vertex`/`Edge` object API itself
//! (root tracking, identity `equals`) has no Rust counterpart —
//! recorded in `docs/workflow/probe-adaptation.md`, utilconf slice.

use flex_linker::link::{LinkUnit, link_console};

fn unit(name: &str, def: &str, abc: u8) -> LinkUnit {
    LinkUnit::new(name, &[def], vec![abc], false)
}

#[test]
fn topological_sort_visits_dependencies_before_dependants() {
    // Reverse-inserted chain C -> B -> A (C inherits B, B inherits
    // A): indegree-zero seeding visits A first regardless of
    // insertion id order (`Algorithms.java:58-93`).
    let mut c = unit("C.as", "C", 3);
    c.inherits.push(flex_ids::QName::parse_any("B"));
    let mut b = unit("B.as", "B", 2);
    b.inherits.push(flex_ids::QName::parse_any("A"));
    let a = unit("A.as", "A", 1);
    let abcs = link_console(&[c, b, a]).unwrap();
    assert_eq!(abcs, vec![vec![1], vec![2], vec![3]]);
}

#[test]
fn missing_dependency_defines_no_edge() {
    // `dependencyExists(name, dep)` is false when either vertex is
    // absent (`DependencyGraph.java:129-148`), so an inherits entry
    // naming no defined class creates no edge: both vertices stay
    // indegree-zero and export in insertion order.
    let mut a = unit("A.as", "A", 1);
    a.inherits.push(flex_ids::QName::parse_any("Missing"));
    let b = unit("B.as", "B", 2);
    let abcs = link_console(&[a, b]).unwrap();
    assert_eq!(abcs, vec![vec![1], vec![2]]);
}
