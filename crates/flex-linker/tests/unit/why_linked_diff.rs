//! Why-linked delta (`diff_why_linked`) over synthetic report pairs:
//! added/removed/resized scripts, root reachability/exclusive moves,
//! package rollup deltas, and the identical-reports fixed point.
use flex_linker::{
    LinkReport, ReportScript, WhyLinkedDelta, WhyLinkedDeltaKind, analyze_why_linked,
    diff_why_linked, render_why_linked_delta,
};

fn script(
    name: &str,
    size: u64,
    optimized_size: u64,
    definitions: &[&str],
    references: &[&str],
) -> ReportScript {
    ReportScript {
        name: name.to_string(),
        modtime: 0,
        size,
        optimized_size,
        defs: definitions
            .iter()
            .map(std::string::ToString::to_string)
            .collect(),
        pres: Vec::new(),
        deps: references
            .iter()
            .map(std::string::ToString::to_string)
            .collect(),
    }
}

fn analyze(report: &LinkReport) -> flex_linker::WhyLinkedReport {
    analyze_why_linked(report, &[])
}

/// Before: Root→A,B→Shared (160/140). After: A resized (+5/+2), B
/// optimized-only shrink (-2), Shared removed (edges rewired),
/// New.as added under Root (142/117).
fn pair1_delta() -> WhyLinkedDelta {
    let before = LinkReport {
        scripts: vec![
            script("Root.as", 100, 80, &["app:Main"], &["a:A", "b:B"]),
            script("A.as", 10, 10, &["a:A"], &["d:Shared"]),
            script("B.as", 20, 20, &["b:B"], &["d:Shared"]),
            script("Shared.as", 30, 30, &["d:Shared"], &[]),
        ],
        ..Default::default()
    };
    let after = LinkReport {
        scripts: vec![
            script("Root.as", 100, 80, &["app:Main"], &["a:A", "b:B", "n:New"]),
            script("A.as", 15, 12, &["a:A"], &[]),
            script("B.as", 20, 18, &["b:B"], &[]),
            script("New.as", 7, 7, &["n:New"], &[]),
        ],
        ..Default::default()
    };
    diff_why_linked(&analyze(&before), &analyze(&after))
}

/// Before: Root alone reaches Shared. After: a second root Other
/// also reaches Shared, so Root's exclusive size drops by Shared.
fn pair2_delta() -> WhyLinkedDelta {
    let before = LinkReport {
        scripts: vec![
            script("Root.as", 100, 100, &["app:Main"], &["d:Shared"]),
            script("Shared.as", 30, 30, &["d:Shared"], &[]),
        ],
        ..Default::default()
    };
    let after = LinkReport {
        scripts: vec![
            script("Root.as", 100, 100, &["app:Main"], &["d:Shared"]),
            script("Other.as", 50, 50, &["other:Main"], &["d:Shared"]),
            script("Shared.as", 30, 30, &["d:Shared"], &[]),
        ],
        ..Default::default()
    };
    diff_why_linked(&analyze(&before), &analyze(&after))
}

fn script_rows(delta: &WhyLinkedDelta) -> Vec<(&str, WhyLinkedDeltaKind, i64, i64)> {
    delta
        .scripts
        .iter()
        .map(|r| (r.name.as_str(), r.kind, r.size_delta, r.optimized_delta))
        .collect()
}

fn package_rows(delta: &WhyLinkedDelta) -> Vec<(&str, WhyLinkedDeltaKind, i64)> {
    delta
        .packages
        .iter()
        .map(|p| (p.package.as_str(), p.kind, p.size_delta))
        .collect()
}

#[test]
fn delta_reports_added_removed_and_resized_scripts() {
    let delta = pair1_delta();
    assert!(!delta.equal);
    assert_eq!(delta.before_total_size, 160);
    assert_eq!(delta.after_total_size, 142);
    assert_eq!(delta.total_size_delta, -18);
    assert_eq!(delta.before_total_optimized_size, 140);
    assert_eq!(delta.after_total_optimized_size, 117);
    assert_eq!(delta.total_optimized_delta, -23);
    assert_eq!(
        script_rows(&delta),
        [
            ("A.as", WhyLinkedDeltaKind::Changed, 5, 2),
            ("B.as", WhyLinkedDeltaKind::Changed, 0, -2),
            ("New.as", WhyLinkedDeltaKind::Added, 7, 7),
            ("Shared.as", WhyLinkedDeltaKind::Removed, -30, -30),
        ]
    );
    let script_sum: i64 = delta.scripts.iter().map(|r| r.size_delta).sum();
    assert_eq!(script_sum, delta.total_size_delta);

    let text = render_why_linked_delta(&delta);
    for needle in [
        "why-linked-diff equal=false total_size_delta=-18",
        "script changed A.as size_delta=+5 optimized_size_delta=+2",
        "script added New.as size_delta=+7",
        "script removed Shared.as size_delta=-30",
        "package removed d scripts_delta=-1 size_delta=-30",
    ] {
        assert!(text.contains(needle), "missing {needle} in:\n{text}");
    }
}

#[test]
fn delta_root_and_package_rollups_follow_script_moves() {
    let delta = pair1_delta();
    // The single inferred root's reach total moved with the totals.
    assert_eq!(delta.roots.len(), 1);
    let root = &delta.roots[0];
    assert_eq!(root.root, "Root.as");
    assert_eq!(root.kind, WhyLinkedDeltaKind::Changed);
    assert_eq!(root.size_delta, -18);
    assert_eq!(root.exclusive_delta, -18);

    // Package deltas partition the same total move (b moves on
    // optimized_size only, so its size_delta stays 0).
    assert_eq!(
        package_rows(&delta),
        [
            ("a", WhyLinkedDeltaKind::Changed, 5),
            ("b", WhyLinkedDeltaKind::Changed, 0),
            ("d", WhyLinkedDeltaKind::Removed, -30),
            ("n", WhyLinkedDeltaKind::Added, 7),
        ]
    );
    let package_sum: i64 = delta.packages.iter().map(|p| p.size_delta).sum();
    assert_eq!(package_sum, delta.total_size_delta);
}

#[test]
fn delta_surfaces_root_reachability_and_exclusive_moves() {
    let delta = pair2_delta();
    assert_eq!(delta.total_size_delta, 50);
    let scripts: Vec<(&str, WhyLinkedDeltaKind)> = delta
        .scripts
        .iter()
        .map(|r| (r.name.as_str(), r.kind))
        .collect();
    assert_eq!(scripts, [("Other.as", WhyLinkedDeltaKind::Added)]);

    assert_eq!(delta.roots.len(), 2);
    let other = &delta.roots[0];
    assert_eq!(other.root, "Other.as");
    assert_eq!(other.kind, WhyLinkedDeltaKind::Added);
    assert_eq!(other.scripts_delta, 2);
    assert_eq!(other.size_delta, 80);
    assert_eq!(other.exclusive_delta, 50);
    let root = &delta.roots[1];
    assert_eq!(root.root, "Root.as");
    assert_eq!(root.kind, WhyLinkedDeltaKind::Changed);
    assert_eq!(root.scripts_delta, 0);
    assert_eq!(root.size_delta, 0);
    // Exclusive was Root+Shared (130), now Root alone (100).
    assert_eq!(root.exclusive_delta, -30);
}

#[test]
fn delta_package_rollup_only_new_package_moves_on_shared_root() {
    let delta = pair2_delta();
    // app/d rollups are identical; only the new package moves.
    assert_eq!(delta.packages.len(), 1);
    assert_eq!(delta.packages[0].package, "other");
    assert_eq!(delta.packages[0].kind, WhyLinkedDeltaKind::Added);
    assert_eq!(delta.packages[0].size_delta, 50);
}

#[test]
fn identical_reports_yield_empty_equal_delta() {
    let report = LinkReport {
        scripts: vec![
            script("Root.as", 100, 80, &["app:Main"], &["a:A"]),
            script("A.as", 10, 10, &["a:A"], &[]),
        ],
        ..Default::default()
    };
    let delta = diff_why_linked(&analyze(&report), &analyze(&report));
    assert!(delta.equal);
    assert!(delta.scripts.is_empty());
    assert!(delta.roots.is_empty());
    assert!(delta.packages.is_empty());
    assert_eq!(delta.total_size_delta, 0);
    assert_eq!(delta.total_optimized_delta, 0);
    let text = render_why_linked_delta(&delta);
    assert_eq!(
        text,
        "why-linked-diff equal=true total_size_delta=+0 before_total_size=110 after_total_size=110 total_optimized_size_delta=+0 before_total_optimized_size=90 after_total_optimized_size=90\n"
    );
}
