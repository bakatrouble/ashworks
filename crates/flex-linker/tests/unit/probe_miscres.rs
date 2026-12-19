//! Java probe adaptation for `mr-linker-probe`:
//! `ConsoleApplication.generate` (`ConsoleApplication.java:61-147`)
//! dependency extraction and export.
//!
//! Already covered elsewhere and not repeated: duplicate source
//! paths keeping the last unit, cycle truncation and the
//! unresolved-prerequisite walk (`linker_fidelity`), and the
//! plain main-last ordering (`link_basic`). The probe's
//! `CULinkable.addDep`/`dependsOn`/`toString` direct calls and the
//! `LinkingFailed` error-count arm have no Rust surface on
//! `link_console` (no `CULinkable` wrapper type, no error-count
//! input) — recorded in `docs/workflow/probe-adaptation.md`, as is
//! the null-`main` tail Java appends for root-less unit lists.

use flex_linker::link::{LinkUnit, link_console};

fn unit(name: &str, defs: &[&str], abc: &[u8], is_root: bool) -> LinkUnit {
    LinkUnit::new(name, defs, abc.to_vec(), is_root)
}

#[test]
fn console_unknown_and_duplicate_inheritance_edges_keep_order() {
    // `extractCompilationUnitInfo` (`ConsoleApplication.java:73-120`):
    // an inheritance name with no defining unit contributes no edge
    // and no vertex (`qnames.get` null arm, :110-127), and the
    // `dependencyExists` guard adds each (tail, head) edge once, so
    // a duplicated inheritance entry exports in the same topological
    // order as a single one. `Algorithms.topologicalSort` then
    // exports B (the only indegree-zero vertex), A, and finally the
    // root's bytes last (`exportDependencies`, :122-147).
    let mut a = unit("A.as", &["A"], &[1], false);
    a.inherits.push(flex_ids::QName::parse_any("pkg.Missing"));
    a.inherits.push(flex_ids::QName::parse_any("B"));
    a.inherits.push(flex_ids::QName::parse_any("B"));
    let b = unit("B.as", &["B"], &[2], false);
    let mut main = unit("Main.as", &["Main"], &[3], true);
    main.inherits.push(flex_ids::QName::parse_any("A"));
    let abcs = link_console(&[a, b, main]).unwrap();
    // Topological membership: B before A before root; no loss/dup.
    assert_eq!(abcs.len(), 3);
    let pos = |want: &[u8]| {
        abcs.iter()
            .position(|v| v.as_slice() == want)
            .expect("present")
    };
    assert!(pos(&[2]) < pos(&[1]) && pos(&[1]) < pos(&[3]), "{abcs:?}");
}

#[test]
fn console_internal_unit_exports_nothing_but_edges_still_visit() {
    // `exportDependencies` visits every vertex but exports only
    // non-internal units (`ConsoleApplication.java:122-147`:
    // `if (!u.getSource().isInternal())`); the visit still relaxes
    // the internal unit's successors. The port encodes
    // `Source.isInternal()` as the `internal:` name prefix
    // (`link/console.rs:22-24`), so an internal unit between B and
    // the root contributes no ABC while B still exports first and
    // the root's bytes close the list.
    let mut gen_unit = unit("internal:Gen.as", &["Gen"], &[9], false);
    gen_unit.inherits.push(flex_ids::QName::parse_any("B"));
    let b = unit("B.as", &["B"], &[2], false);
    let mut main = unit("Main.as", &["Main"], &[3], true);
    main.inherits.push(flex_ids::QName::parse_any("Gen"));
    let abcs = link_console(&[gen_unit, b, main]).unwrap();
    assert_eq!(abcs.len(), 2);
    assert!(
        !abcs.contains(&vec![9]),
        "internal unit exports nothing: {abcs:?}"
    );
    let pos = |want: &[u8]| {
        abcs.iter()
            .position(|v| v.as_slice() == want)
            .expect("present")
    };
    assert!(pos(&[2]) < pos(&[3]), "prerequisite before root: {abcs:?}");
}
