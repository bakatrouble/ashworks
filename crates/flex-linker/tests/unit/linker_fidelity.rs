//! FLEX-83 linker fidelity (cluster N): `ConsoleApplication.generate`
//! (`ConsoleApplication.java:61-147`, `LinkerAPI.linkConsole:99`),
//! `CULinkable` prereq/dep split (`CULinkable.java:37-48`) and
//! `DependencyWalker` unresolved tracking (`DependencyWalker.java:248-285`)
//! against synthetic units.

use flex_linker::link::{LinkUnit, link_console, unresolved_symbols_with_framework};
use std::collections::HashSet;

fn unit(name: &str, defs: &[&str], abc: &[u8], is_root: bool) -> LinkUnit {
    LinkUnit::new(name, defs, abc.to_vec(), is_root)
}

#[test]
fn console_dedups_source_paths_last_unit_wins() {
    // Java: vertices keyed by source path (`ConsoleApplication.java:84-88`),
    // the path->unit map overwrites (`put` at :84), so only the LAST unit
    // at a duplicated path exports, once.
    let first = unit("A.as", &["A"], &[1], false);
    let second = unit("A.as", &["A"], &[2], false);
    let main = unit("Main.as", &["Main"], &[3], true);
    let mut main = main;
    main.inherits.push(flex_ids::QName::parse_any("A"));
    let abcs = link_console(&[first, second, main]).unwrap();
    assert_eq!(abcs, vec![vec![2], vec![3]]);
}

#[test]
fn console_cycle_truncates_like_topological_sort() {
    // Java `Algorithms.topologicalSort` (`Algorithms.java:74-93`) never
    // visits indegree-stuck vertices; `generate` exports the rest.
    let mut a = unit("A.as", &["A"], &[1], false);
    a.inherits.push(flex_ids::QName::parse_any("B"));
    let mut b = unit("B.as", &["B"], &[2], false);
    b.inherits.push(flex_ids::QName::parse_any("A"));
    let c = unit("C.as", &["C"], &[3], false);
    let main = unit("Main.as", &["Main"], &[4], true);
    let abcs = link_console(&[a, b, c, main]).unwrap();
    assert_eq!(abcs, vec![vec![3], vec![4]]);
}

#[test]
fn unresolved_covers_inheritance_prerequisites() {
    // Java `resolve` runs over prerequisites too (`DependencyWalker.java:199-202`
    // feeding `:264-270` unresolved), and `FlexMovie.generate` fatals on
    // unresolved names outside externs (`FlexMovie.java:261-277`).
    let mut main = unit("Main.as", &["Main"], &[1], true);
    main.inherits
        .push(flex_ids::QName::parse_any("pkg.Missing"));
    let missing = unresolved_symbols_with_framework(&[main], &[], None, &HashSet::new());
    assert_eq!(missing, vec!["pkg.Missing".to_string()]);
}
