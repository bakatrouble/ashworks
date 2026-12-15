//! `emission_order` queue discipline (synthetic graph): mirrors Java
//! `DependencyWalker.traverse` — FIFO seeds resolved up front, pop
//! runs a prerequisite DFS (post-order visit), `di` deps discovered
//! during the DFS enqueue *behind* the remaining seeds, visited state
//! shared across frames. Measured against `DependencyWalker.java`
//! (queue `add` at visit, `removeFirst` per pop).

use flex_linker::{EmitNode, LinkUnit, emission_order};

fn unit(name: &str, defs: &[&str]) -> LinkUnit {
    LinkUnit::new(name, defs, Vec::new(), false)
}

fn with_edges(mut unit: LinkUnit, inherits: &[&str], refs: &[(&str, &str)]) -> LinkUnit {
    unit.inherits = inherits
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    unit.references = refs.iter().map(|(r, _)| (*r).to_string()).collect();
    unit.dep_kinds = refs.iter().map(|(_, k)| (*k).to_string()).collect();
    unit
}

#[test]
fn deferred_deps_enqueue_behind_remaining_seeds() {
    // Seeds [A, B]; A -(pi)-> P -(e)-> X; A -(e)-> Y.
    // Java: pop A, DFS visits P (enqueues X behind seed B), visits A
    // (enqueues Y), pop B, pop X, pop Y => [P, A, B, X, Y]. Draining
    // discovered deps before the next seed would give [P, A, X, Y, B].
    let units = vec![
        with_edges(unit("A.as", &["A"]), &["P"], &[("Y", "e")]),
        with_edges(unit("P.as", &["P"]), &[], &[("X", "e")]),
        unit("B.as", &["B"]),
        unit("X.as", &["X"]),
        unit("Y.as", &["Y"]),
    ];
    let seeds: Vec<String> = ["A", "B"]
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    let (loader, app) = emission_order(&units, &[], &[], &seeds);
    assert!(loader.is_empty());
    assert_eq!(
        app,
        [
            EmitNode::Unit(1),
            EmitNode::Unit(0),
            EmitNode::Unit(2),
            EmitNode::Unit(3),
            EmitNode::Unit(4)
        ]
    );
}

/// Batch 1 (`plan-parity-phaseout.md`): prerequisites are visited in
/// recorded order (prereq-first post-order preserved), and deps
/// enqueue in recorded order — no hash-bucket tiebreak.
#[test]
fn prerequisites_and_deps_follow_recorded_order() {
    let units = vec![
        with_edges(
            unit("A.as", &["A"]),
            &["P2", "P1"],
            &[("Y", "e"), ("X", "e")],
        ),
        unit("P1.as", &["P1"]),
        unit("P2.as", &["P2"]),
        unit("X.as", &["X"]),
        unit("Y.as", &["Y"]),
    ];
    let seeds: Vec<String> = ["A"].iter().map(std::string::ToString::to_string).collect();
    let (loader, app) = emission_order(&units, &[], &[], &seeds);
    assert!(loader.is_empty());
    // DFS over pres in recorded order: P2, then P1, then A; A's deps
    // enqueue Y then X in recorded order.
    assert_eq!(
        app,
        [
            EmitNode::Unit(2),
            EmitNode::Unit(1),
            EmitNode::Unit(0),
            EmitNode::Unit(4),
            EmitNode::Unit(3),
        ]
    );
}

#[test]
fn visited_state_is_shared_across_frames() {
    // Loader frame consumes L; the app frame's prerequisite DFS over
    // A -> L must not re-emit it.
    let units = vec![
        with_edges(unit("A.as", &["A"]), &["L"], &[]),
        unit("L.as", &["L"]),
    ];
    let loader_seeds: Vec<String> = ["L"].iter().map(std::string::ToString::to_string).collect();
    let app_seeds: Vec<String> = ["A"].iter().map(std::string::ToString::to_string).collect();
    let (loader, app) = emission_order(&units, &[], &loader_seeds, &app_seeds);
    assert_eq!(loader, [EmitNode::Unit(1)]);
    assert_eq!(app, [EmitNode::Unit(0)]);
}
