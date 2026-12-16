//! Why-linked analysis over synthetic link-report graphs: diamond
//! deps, root-only units, cycles, unreachable/unknown roots, and
//! extern/pruned edges that must not become entries.
use flex_linker::{LinkReport, ReportScript, analyze_why_linked, render_why_linked};

fn script(
    name: &str,
    size: u64,
    definitions: &[&str],
    prereqs: &[&str],
    references: &[&str],
) -> ReportScript {
    ReportScript {
        name: name.to_string(),
        modtime: 0,
        size,
        optimized_size: size,
        defs: definitions
            .iter()
            .map(std::string::ToString::to_string)
            .collect(),
        pres: prereqs
            .iter()
            .map(std::string::ToString::to_string)
            .collect(),
        deps: references
            .iter()
            .map(std::string::ToString::to_string)
            .collect(),
    }
}

fn via_defs(entry: &flex_linker::WhyLinkedEntry) -> Vec<Option<String>> {
    entry
        .chains
        .first()
        .expect("one chain")
        .iter()
        .map(|step| step.via_def.clone())
        .collect()
}

fn chain_names(report: &flex_linker::WhyLinkedReport, script_name: &str) -> Vec<Vec<String>> {
    let entry = report
        .entries
        .iter()
        .find(|e| e.name == script_name)
        .expect("entry present");
    entry
        .chains
        .iter()
        .map(|chain| chain.iter().map(|step| step.script.clone()).collect())
        .collect()
}

fn diamond() -> LinkReport {
    LinkReport {
        scripts: vec![
            script("Shared.as", 30, &["d:Shared"], &[], &[]),
            script("B.as", 20, &["b:B"], &[], &["d:Shared"]),
            script("Root.as", 100, &["app:Main"], &[], &["a:A", "b:B"]),
            script("A.as", 10, &["a:A"], &[], &["d:Shared"]),
        ],
        externals: vec![],
        missing: vec![],
    }
}

#[test]
fn diamond_single_inferred_root_names_shortest_chain() {
    let report = analyze_why_linked(&diamond(), &[]);
    assert!(report.roots_inferred);
    assert_eq!(report.roots, ["Root.as"]);
    assert!(report.unreachable.is_empty(), "{:?}", report.unreachable);

    // Shortest chain: Root -> A -> Shared (A before B by name order).
    assert_eq!(
        chain_names(&report, "Shared.as"),
        [vec!["Root.as", "A.as", "Shared.as"]]
    );
    let shared = report.entry_for_def("d.Shared").expect("shared entry");
    assert_eq!(shared.roots, ["Root.as"]);
    assert_eq!(shared.pulled_by, ["A.as", "B.as"]);
    assert_eq!(
        via_defs(shared),
        [None, Some("a:A".to_string()), Some("d:Shared".to_string())]
    );
}

#[test]
fn diamond_size_attribution_totals_shares_and_root() {
    let report = analyze_why_linked(&diamond(), &[]);
    assert_eq!(report.total_size, 160);
    assert_eq!(report.total_optimized_size, 160);
    let shared = report.entry_for_def("d:Shared").expect("shared entry");
    assert_eq!(shared.share_permille, 187); // 30/160, integer permille

    assert_eq!(report.root_attribution.len(), 1);
    let root = &report.root_attribution[0];
    assert_eq!(root.root, "Root.as");
    assert_eq!(root.scripts, 4);
    assert_eq!(root.size, 160);
    assert_eq!(root.exclusive_size, 160);
}

#[test]
fn multi_root_diamond_splits_exclusive_and_shared_sizes() {
    let mut input = diamond();
    input
        .scripts
        .push(script("Other.as", 50, &["other:Main"], &[], &["d:Shared"]));
    // One root by def, one by script name.
    let report = analyze_why_linked(&input, &["app:Main".to_string(), "Other.as".to_string()]);
    assert!(!report.roots_inferred);
    assert_eq!(report.roots, ["Other.as", "Root.as"]);

    let shared = report.entry_for_def("d:Shared").expect("shared entry");
    assert_eq!(shared.roots, ["Other.as", "Root.as"]);
    assert_eq!(
        chain_names(&report, "Shared.as"),
        [
            vec!["Other.as", "Shared.as"],
            vec!["Root.as", "A.as", "Shared.as"]
        ]
    );
    // A is reached only from Root.as: exclusive to that root.
    let a = report.entry_for_def("a:A").expect("a entry");
    assert_eq!(a.roots, ["Root.as"]);

    let by_root: std::collections::HashMap<&str, &flex_linker::WhyLinkedRoot> = report
        .root_attribution
        .iter()
        .map(|r| (r.root.as_str(), r))
        .collect();
    let root = by_root["Root.as"];
    assert_eq!(root.scripts, 4);
    assert_eq!(root.size, 160); // shared counted per reaching root
    assert_eq!(root.exclusive_size, 130); // 160 - shared 30
    let other = by_root["Other.as"];
    assert_eq!(other.scripts, 2);
    assert_eq!(other.size, 80);
    assert_eq!(other.exclusive_size, 50);
}

#[test]
fn root_only_unit_itself_inferred_root() {
    let mut input = diamond();
    input
        .scripts
        .push(script("Solo.as", 5, &["solo:Solo"], &[], &[]));
    let report = analyze_why_linked(&input, &[]);
    assert_eq!(report.roots, ["Root.as", "Solo.as"]);
    assert_eq!(chain_names(&report, "Solo.as"), [vec!["Solo.as"]]);
    let solo = report.entry_for_def("solo:Solo").expect("solo entry");
    assert_eq!(solo.chains[0][0].via_def, None);
    assert!(solo.pulled_by.is_empty());
    assert_eq!(report.total_size, 165);
}

#[test]
fn pure_cycle_component_falls_back_to_smallest_root() {
    let input = LinkReport {
        scripts: vec![
            script("Y.as", 2, &["y:Y"], &[], &["x:X"]),
            script("X.as", 1, &["x:X"], &[], &["y:Y"]),
        ],
        ..Default::default()
    };
    let report = analyze_why_linked(&input, &[]);
    assert_eq!(report.roots, ["X.as"]);
    assert_eq!(chain_names(&report, "Y.as"), [vec!["X.as", "Y.as"]]);
    assert_eq!(chain_names(&report, "X.as"), [vec!["X.as"]]);
    assert!(report.unreachable.is_empty());
}

#[test]
fn explicit_roots_report_unreachable_and_unknown() {
    let mut input = diamond();
    input
        .scripts
        .push(script("Orphan.as", 7, &["orphan:Thing"], &[], &[]));
    let report = analyze_why_linked(
        &input,
        &["app:Main".to_string(), "nope:Missing".to_string()],
    );
    assert_eq!(report.roots, ["Root.as"]);
    assert_eq!(report.unknown_roots, ["nope:Missing"]);
    assert_eq!(report.unreachable, ["Orphan.as"]);
    let orphan = report.entry_for_def("orphan:Thing").expect("orphan entry");
    assert!(orphan.roots.is_empty());
    assert!(orphan.chains.is_empty());
    // Totals still cover every included script.
    assert_eq!(report.total_size, 167);
    let text = render_why_linked(&report);
    assert!(text.contains("unreachable_from_roots: Orphan.as"), "{text}");
    assert!(text.contains("unknown_roots: nope:Missing"), "{text}");
}

#[test]
fn extern_and_pruned_edges_create_no_entries_or_size() {
    let input = LinkReport {
        scripts: vec![
            script("A.as", 10, &["a:A"], &[], &[]),
            script(
                "Root.as",
                100,
                &["app:Main"],
                &["Object"],
                &["flash.display:Sprite", "org.osmf:Dead", "a:A"],
            ),
        ],
        externals: vec!["flash.display:Sprite".to_string()],
        missing: vec![],
    };
    let report = analyze_why_linked(&input, &[]);
    assert_eq!(report.entries.len(), 2);
    assert_eq!(report.total_size, 110);
    assert_eq!(report.externals, ["flash.display:Sprite"]);
    assert!(report.entry_for_def("flash.display:Sprite").is_none());
    assert!(report.entry_for_def("org.osmf:Dead").is_none());
    let a = report.entry_for_def("a:A").expect("a entry");
    assert_eq!(a.pulled_by, ["Root.as"]);
    assert_eq!(chain_names(&report, "A.as"), [vec!["Root.as", "A.as"]]);
}

#[test]
fn dotted_and_bare_edges_resolve_to_owner() {
    let input = LinkReport {
        scripts: vec![
            script("Widget.as", 40, &["pkg:Widget"], &[], &[]),
            script("Root.as", 60, &["app:Main"], &[], &["Widget", "pkg.Widget"]),
        ],
        ..Default::default()
    };
    let report = analyze_why_linked(&input, &["app:Main".to_string()]);
    let widget = report.entry_for_def("Widget").expect("bare widget entry");
    assert_eq!(widget.name, "Widget.as");
    assert_eq!(widget.pulled_by, ["Root.as"]);
    assert_eq!(
        chain_names(&report, "Widget.as"),
        [vec!["Root.as", "Widget.as"]]
    );
}

#[test]
fn bare_edge_resolves_when_one_script_owns_two_same_simple_defs() {
    let input = LinkReport {
        scripts: vec![
            script("Widgets.as", 40, &["a:Widget", "b:Widget"], &[], &[]),
            script("Root.as", 60, &["app:Main"], &[], &["Widget"]),
        ],
        ..Default::default()
    };
    let report = analyze_why_linked(&input, &["app:Main".to_string()]);
    let widgets = report.entry_for_def("a:Widget").expect("widgets entry");
    assert_eq!(widgets.name, "Widgets.as");
    assert_eq!(widgets.pulled_by, ["Root.as"]);
}

#[test]
fn duplicate_def_first_owner_wins() {
    let input = LinkReport {
        scripts: vec![
            script("First.as", 3, &["dup:Thing"], &[], &[]),
            script("Second.as", 4, &["dup:Thing"], &[], &[]),
            script("Root.as", 5, &["app:Main"], &[], &["dup:Thing"]),
        ],
        ..Default::default()
    };
    let report = analyze_why_linked(&input, &[]);
    let first = report.entry_for_def("dup:Thing").expect("owner entry");
    assert_eq!(first.name, "First.as");
    assert_eq!(first.pulled_by, ["Root.as"]);
    let second = report
        .entries
        .iter()
        .find(|e| e.name == "Second.as")
        .expect("second entry");
    assert!(second.pulled_by.is_empty());
    assert_eq!(second.roots, ["Second.as"]);
}

#[test]
fn render_carries_totals_roots_and_chains() {
    let report = analyze_why_linked(&diamond(), &[]);
    let text = render_why_linked(&report);
    for needle in [
        "why-linked scripts=4 roots_inferred=true total_size=160 total_optimized_size=160",
        "root Root.as scripts=4 size=160 optimized_size=160 exclusive_size=160",
        "script Shared.as size=30 optimized_size=30 share=18.7% defs=[d:Shared]",
        "root Root.as: Root.as --[a:A]--> A.as --[d:Shared]--> Shared.as",
        "pulled_by: A.as, B.as",
        "externals=0 missing=0",
    ] {
        assert!(text.contains(needle), "missing {needle} in:\n{text}");
    }
    // Entries render sorted by name regardless of report order.
    let pos = |needle: &str| text.find(needle).expect("present");
    assert!(pos("script A.as") < pos("script B.as"), "{text}");
    assert!(pos("script B.as") < pos("script Root.as"), "{text}");
}

#[test]
fn package_rollup_groups_by_first_def_package() {
    let report = analyze_why_linked(&diamond(), &[]);
    let rows: Vec<(&str, usize, u64)> = report
        .packages
        .iter()
        .map(|p| (p.package.as_str(), p.scripts, p.size))
        .collect();
    assert_eq!(
        rows,
        [("a", 1, 10), ("app", 1, 100), ("b", 1, 20), ("d", 1, 30)]
    );
    // Package totals partition the report total exactly.
    let summed: u64 = report.packages.iter().map(|p| p.size).sum();
    assert_eq!(summed, report.total_size);

    // Bare defs land in the default package; a multi-package script
    // groups by its first sorted def. Dotted and colon defs agree.
    let input = LinkReport {
        scripts: vec![
            script("Main.as", 5, &["Main"], &[], &[]),
            script("W.as", 7, &["zeta:Z", "alpha.A"], &[], &[]),
        ],
        ..Default::default()
    };
    let report = analyze_why_linked(&input, &[]);
    let text = render_why_linked(&report);
    assert!(
        text.contains("package (default) scripts=1 size=5"),
        "{text}"
    );
    assert!(text.contains("package alpha scripts=1 size=7"), "{text}");
}

#[test]
fn empty_report_is_zero_not_panic() {
    let report = analyze_why_linked(&LinkReport::default(), &[]);
    assert!(report.entries.is_empty());
    assert_eq!(report.total_size, 0);
    assert!(report.entry_for_def("anything").is_none());
    let text = render_why_linked(&report);
    assert!(
        text.contains("scripts=0 roots_inferred=true total_size=0"),
        "{text}"
    );
}
