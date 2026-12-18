//! Corpus contract tests: manifest shape, blessed-tree
//! completeness and seed presence.

use golden_harness::corpus::{blessed_dir, case_dir, corpus, sdk_src_dir, workspace_root};
use golden_harness::spec::{json_bool, json_int, json_str};

#[test]
fn corpus_has_three_hundred_and_sixty_six_cases() {
    let cases = corpus();
    assert_eq!(
        cases.len(),
        366,
        "curated corpus size changed; update matrix + blessed tree"
    );
    // Names unique.
    let mut names: Vec<&str> = cases.iter().map(|c| c.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 366, "duplicate case names");
    // Tiers/kinds follow the inventory contract (§8): tier 0..=3 and a
    // known kind per row (reads the `Case` metadata fields).
    for case in &cases {
        assert!(case.tier <= 3, "bad tier for {}: {}", case.name, case.tier);
        assert!(
            matches!(
                case.kind,
                "mxml" | "as" | "css" | "fxg" | "xml" | "ant-xml" | "mxml-config"
            ),
            "bad kind for {}: {}",
            case.name,
            case.kind
        );
    }
}

#[test]
fn corpus_sources_exist_in_checkout() {
    let root = sdk_src_dir();
    assert!(root.is_dir(), "SDK checkout missing: {}", root.display());
    let mut missing = Vec::new();
    for case in corpus() {
        if !root.join(case.src).is_file() {
            missing.push(case.src.to_string());
        }
    }
    assert!(missing.is_empty(), "missing corpus sources: {missing:?}");
}

#[test]
fn blessed_manifest_complete() {
    let mut problems = Vec::new();
    for case in corpus() {
        let dir = case_dir(case.name);
        if !dir.join("spec.json").is_file() {
            problems.push(format!(
                "{}: missing spec.json (run tests/collect_blessed.sh)",
                case.name
            ));
            continue;
        }
        for f in ["stdout.txt", "stderr.txt"] {
            if !dir.join(f).is_file() {
                problems.push(format!("{}: missing {f}", case.name));
            }
        }
        let spec = std::fs::read_to_string(dir.join("spec.json")).unwrap_or_default();
        let blessed_exit = json_int(&spec, "blessed_exit").unwrap_or(-99);
        if blessed_exit == 0 {
            // Successful reference compile must have blessed all artifacts.
            for f in ["link-report.xml", "output.swf"] {
                if !dir.join(f).is_file() {
                    problems.push(format!("{}: exit 0 but missing {f}", case.name));
                }
            }
            if json_bool(&spec, "swf_stable") == Some(false) {
                // swf-order-unstable: presence + size only, no masked hash.
                continue;
            }
            if json_str(&spec, "swf_masked_sha256").is_none() {
                problems.push(format!("{}: exit 0 but no swf_masked_sha256", case.name));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "blessed manifest gaps:\n{}",
        problems.join("\n")
    );
}

#[test]
fn corpus_flags_parse() {
    let cases = corpus();
    let unstable: Vec<&str> = cases
        .iter()
        .filter(|c| c.flags.split(',').any(|f| f == "swf-order-unstable"))
        .map(|c| c.name)
        .collect();
    assert_eq!(
        unstable,
        vec![
            "spark-form",
            "fxg-compile-tests",
            "spark-deferredinstantiation"
        ],
        "unexpected unstable flags: {unstable:?}"
    );
    // Package-form staging is spec-driven: only fxg-compile-tests stages
    // .fxg siblings (into fxg/views/, its xmlns:local package layout).
    for case in &cases {
        let dirs = case.pkg_sibling_dirs();
        if case.name == "fxg-compile-tests" {
            assert_eq!(dirs, vec!["fxg/views"], "pkg dirs for {}", case.name);
        } else {
            assert!(
                dirs.is_empty(),
                "unexpected pkg dirs for {}: {dirs:?}",
                case.name
            );
        }
    }
}

#[test]
fn fuzz_seeds_present() {
    let fuzz = workspace_root().join("test/fuzz").join("seeds");
    for scanner in ["mxml", "asc"] {
        let dir = fuzz.join(scanner);
        assert!(dir.is_dir(), "missing fuzz seeds dir: {}", dir.display());
        let count = std::fs::read_dir(&dir)
            .expect("read seeds")
            .filter(|e| e.as_ref().is_ok_and(|e| e.path().is_file()))
            .count();
        assert!(
            count >= 6,
            "want >=6 {scanner} fuzz seeds, found {count} in {}",
            dir.display()
        );
    }
}

#[test]
fn golden_blessed_dir_has_cases_not_placeholder_assertion() {
    // Replaces the Phase-0 skeleton's "blessed dir is empty" test: the
    // corpus is now blessed, so the dir must be populated.
    let dir = blessed_dir();
    assert!(dir.is_dir(), "missing blessed dir: {}", dir.display());
    let cases = dir.join("cases");
    assert!(
        cases.is_dir(),
        "missing blessed cases dir: {}",
        cases.display()
    );
}
