//! `external-defs` collection (`report_externs::collect_externals`):
//! Java `DependencyWalker.dump` prints an external only when it was
//! actually depended on (`DependencyWalker.java:329`), so closure
//! externs that only arrived via wildcard/bare-package import
//! expansion roots stay invisible, while depended-on externs and
//! unresolvable deps still surface as `ext`/`missing`.

use std::collections::HashSet;

use flex_compiler::mxmlc::cli::report_externs::collect_externals;
use flex_linker::{LinkReport, ReportScript};

fn script(deps: &[&str], pres: &[&str]) -> ReportScript {
    ReportScript {
        name: "App.mxml".to_string(),
        modtime: 0,
        size: 1,
        optimized_size: 1,
        defs: vec!["App".to_string()],
        pres: pres.iter().map(|s| (*s).to_string()).collect(),
        deps: deps.iter().map(|s| (*s).to_string()).collect(),
    }
}

fn is_player_extern(id: &str) -> bool {
    id.starts_with("flash.")
}

#[test]
fn expansion_only_closure_externs_stay_invisible() {
    let mut report = LinkReport {
        scripts: vec![script(&["flash.net:URLRequest"], &[])],
        ..Default::default()
    };
    let linked: HashSet<String> = HashSet::from(["App".to_string()]);
    let traversed: HashSet<String> = HashSet::new();
    // `flash.net.FileReference`/`NetStream` model the bare-package
    // expansion flood: visited as closure roots, never depended on.
    let extern_first: HashSet<String> = [
        "flash.net.URLRequest",
        "flash.net.FileReference",
        "flash.net.NetStream",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    collect_externals(
        &mut report,
        &linked,
        &is_player_extern,
        false,
        &traversed,
        &extern_first,
    );
    assert_eq!(report.externals, ["flash.net:URLRequest"]);
    assert!(report.missing.is_empty(), "missing: {:?}", report.missing);
}

#[test]
fn depended_on_extern_via_prereq_surfaces_folded() {
    let mut report = LinkReport {
        scripts: vec![script(&[], &["flash.geom:Point"])],
        ..Default::default()
    };
    let linked: HashSet<String> = HashSet::from(["App".to_string()]);
    let traversed: HashSet<String> = HashSet::new();
    let extern_first: HashSet<String> = ["flash.geom.Point".to_string()].into_iter().collect();
    collect_externals(
        &mut report,
        &linked,
        &is_player_extern,
        false,
        &traversed,
        &extern_first,
    );
    assert_eq!(report.externals, ["flash.geom:Point"]);
    assert!(report.missing.is_empty(), "missing: {:?}", report.missing);
}

#[test]
fn undepended_extern_first_missing_stays_invisible_and_linked_skipped() {
    let mut report = LinkReport {
        scripts: vec![script(&["com.example:Linked", "com.example:Gone"], &[])],
        ..Default::default()
    };
    let linked: HashSet<String> = ["com.example:Linked".to_string()].into_iter().collect();
    let traversed: HashSet<String> = HashSet::new();
    let extern_first: HashSet<String> = [
        "com.example:Linked".to_string(),
        "com.example:NeverDepended".to_string(),
    ]
    .into_iter()
    .collect();
    collect_externals(
        &mut report,
        &linked,
        &is_player_extern,
        false,
        &traversed,
        &extern_first,
    );
    assert!(
        report.externals.is_empty(),
        "externals: {:?}",
        report.externals
    );
    assert_eq!(report.missing, ["com.example:Gone"]);
}

#[test]
fn inheritance_only_gate_still_hides_untraversed_dep() {
    let mut report = LinkReport {
        scripts: vec![script(&["flash.net:URLRequest"], &[])],
        ..Default::default()
    };
    let linked: HashSet<String> = HashSet::from(["App".to_string()]);
    let traversed: HashSet<String> = HashSet::new();
    let extern_first: HashSet<String> = ["flash.net:URLRequest".to_string()].into_iter().collect();
    collect_externals(
        &mut report,
        &linked,
        &is_player_extern,
        true,
        &traversed,
        &extern_first,
    );
    assert!(
        report.externals.is_empty(),
        "externals: {:?}",
        report.externals
    );
    assert!(report.missing.is_empty(), "missing: {:?}", report.missing);
}
