//! Corpus contract tests: manifest shape, blessed-tree
//! completeness and seed presence.

use golden_harness::corpus::{Case, blessed_dir, case_dir, corpus, sdk_src_dir, workspace_root};
use golden_harness::spec::{json_bool, json_int, json_str};

#[test]
fn corpus_has_two_hundred_and_six_cases() {
    let cases = corpus();
    assert_eq!(
        cases.len(),
        206,
        "curated corpus size changed; update matrix + blessed tree"
    );
    // Names unique.
    let mut names: Vec<&str> = cases.iter().map(|c| c.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 206, "duplicate case names");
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

struct StageSpecExpect {
    root: Option<&'static str>,
    glob: &'static str,
    dest: Option<&'static str>,
    rel_src: &'static str,
}

/// Check one case's declared stage-root and sibling specs.
fn assert_case_stage_spec(case: &Case) {
    let specs = case.sibling_specs();
    let expected = match case.name {
        "spark-layoutdirection" | "spark-fxg2runtime" => Some(StageSpecExpect {
            root: Some("frameworks/tests/basicTests"),
            glob: "../../basicImage.jpg",
            dest: None,
            rel_src: "spark/views/",
        }),
        "spark-advancedstyleclient" => Some(StageSpecExpect {
            root: None,
            glob: "styleTest/*.as",
            dest: Some("spark/views/styleTest"),
            rel_src: "AdvancedStyleClientTests.mxml",
        }),
        "dmv-odg" => Some(StageSpecExpect {
            root: Some("frameworks/tests/basicTests"),
            glob: "DataIntro.as",
            dest: None,
            rel_src: "dmv/views/ODGTests.mxml",
        }),
        // Theme skins stage at their `src/`-relative package path
        // (`root:` only, no siblings): staged rel keeps the package
        // directories so the source-path package check passes.
        "arcade-borderskin"
        | "arcade-defaultitemrenderer"
        | "arcade-scrollerskin"
        | "arcade-skinnablecontainerskin"
        | "arcade-textareaskin"
        | "arcade-applicationskin"
        | "arcade-comboboxtextinputskin"
        | "arcade-numericsteppertextinputskin"
        | "arcade-panelskin"
        | "arcade-skinnabledatacontainerskin"
        | "arcade-textareaborderskin"
        | "arcade-textinputborderskin"
        | "arcade-textinputskin"
        | "arcade-titlewindowclosebuttonskin"
        | "arcade-videoplayerscrubbartrackskin-fullscreen"
        | "arcade-videoplayerscrubbartrackskin-normal" => Some(StageSpecExpect {
            root: Some("samples/themes/arcade/src"),
            glob: "",
            dest: None,
            rel_src: "arcade/skins/",
        }),
        "cobalt-buttonskin"
        | "cobalt-defaultitemrenderer"
        | "cobalt-radiobuttonskin"
        | "cobalt-volumebarthumbskin-normal"
        | "cobalt-applicationskin"
        | "cobalt-buttonbarlastbuttonskin"
        | "cobalt-buttonbarmiddlebuttonskin"
        | "cobalt-comboboxbuttonskin"
        | "cobalt-comboboxtextinputskin"
        | "cobalt-defaultcomplexitemrenderer"
        | "cobalt-dropdownlistbuttonskin"
        | "cobalt-hscrollbarthumbskin"
        | "cobalt-hscrollbartrackskin"
        | "cobalt-hsliderthumbskin"
        | "cobalt-hslidertrackskin"
        | "cobalt-numericsteppertextinputskin"
        | "cobalt-panelborderskin"
        | "cobalt-panelskin"
        | "cobalt-scrollbardownbuttonskin"
        | "cobalt-scrollbarleftbuttonskin"
        | "cobalt-scrollbarrightbuttonskin"
        | "cobalt-scrollbarupbuttonskin"
        | "cobalt-scrollerskin"
        | "cobalt-skinnablecontainerskin"
        | "cobalt-skinnabledatacontainerskin"
        | "cobalt-spinnerdecrementbuttonskin"
        | "cobalt-spinnerincrementbuttonskin"
        | "cobalt-tabbarbuttonskin"
        | "cobalt-textareaskin"
        | "cobalt-textinputskin"
        | "cobalt-titlewindowclosebuttonskin"
        | "cobalt-togglebuttonskin"
        | "cobalt-videoplayerfullscreenbuttonskin-normal"
        | "cobalt-videoplayerfullscreenfullscreenbuttonskin-fullscreen"
        | "cobalt-videoplayerfullscreenplaypausebuttonskin-fullscreen"
        | "cobalt-videoplayerfullscreenscrubbartrackskin-fullscreen"
        | "cobalt-videoplayerfullscreenvolumebarthumbskin-fullscreen"
        | "cobalt-videoplayerfullscreenvolumebartrackskin-fullscreen"
        | "cobalt-videoplayerplaypausebuttonskin-normal"
        | "cobalt-videoplayerscrubbarthumbskin-normal"
        | "cobalt-videoplayerscrubbartrackskin-normal"
        | "cobalt-videoplayervolumebartrackskin-normal"
        | "cobalt-vscrollbarthumbskin"
        | "cobalt-vscrollbartrackskin"
        | "cobalt-vsliderthumbskin"
        | "cobalt-vslidertrackskin" => Some(StageSpecExpect {
            root: Some("samples/themes/cobalt/src"),
            glob: "",
            dest: None,
            rel_src: "cobalt/skins/",
        }),
        "graphite-applicationskin"
        | "graphite-buttonskin"
        | "graphite-textinputskin"
        | "graphite-togglebuttonskin"
        | "graphite-volumebartrackskin-fullscreen"
        | "graphite-borderskin"
        | "graphite-buttonbarfirstbuttonskin"
        | "graphite-buttonbarmiddlebuttonskin"
        | "graphite-checkboxskin"
        | "graphite-comboboxtextinputskin"
        | "graphite-dropdownlistbuttonskin"
        | "graphite-fullscreenbuttonskin-fullscreen"
        | "graphite-fullscreenbuttonskin-normal"
        | "graphite-hscrollbarthumbskin"
        | "graphite-hscrollbartrackskin"
        | "graphite-hsliderthumbskin"
        | "graphite-hslidertrackskin"
        | "graphite-numericsteppertextinputskin"
        | "graphite-playpausebuttonskin-fullscreen"
        | "graphite-playpausebuttonskin-normal"
        | "graphite-radiobuttonskin"
        | "graphite-scrollbardownbuttonskin"
        | "graphite-scrollbarleftbuttonskin"
        | "graphite-scrollbarrightbuttonskin"
        | "graphite-scrollbarupbuttonskin"
        | "graphite-scrubbartrackskin-fullscreen"
        | "graphite-scrubbarthumbskin-normal"
        | "graphite-scrubbartrackskin-normal"
        | "graphite-scrollerskin"
        | "graphite-skinnablecontainerskin"
        | "graphite-skinnabledatacontainerskin"
        | "graphite-spinnerdecrementbuttonskin"
        | "graphite-spinnerincrementbuttonskin"
        | "graphite-tabbarbuttonskin"
        | "graphite-textareaskin"
        | "graphite-titlewindowclosebuttonskin"
        | "graphite-volumebarthumbskin-fullscreen"
        | "graphite-volumebarthumbskin-normal"
        | "graphite-volumebartrackskin-normal"
        | "graphite-vscrollbarthumbskin"
        | "graphite-vscrollbartrackskin"
        | "graphite-vsliderthumbskin"
        | "graphite-vslidertrackskin" => Some(StageSpecExpect {
            root: Some("samples/themes/graphite/src"),
            glob: "",
            dest: None,
            rel_src: "graphite/skins/",
        }),
        _ => None,
    };
    let Some(exp) = expected else {
        assert_eq!(
            case.stage_root_prefix(),
            None,
            "unexpected root prefix for {}",
            case.name
        );
        assert!(
            specs.is_empty(),
            "unexpected sib specs for {}: {specs:?}",
            case.name
        );
        return;
    };
    assert_eq!(
        case.stage_root_prefix(),
        exp.root,
        "root prefix for {}",
        case.name
    );
    if exp.glob.is_empty() {
        // Root-only staging: no sibling specs at all.
        assert!(
            specs.is_empty(),
            "unexpected sib specs for {}: {specs:?}",
            case.name
        );
        assert_eq!(
            case.stage_root_prefix(),
            exp.root,
            "root prefix for {}",
            case.name
        );
        assert!(
            case.staged_rel_src().starts_with(exp.rel_src),
            "staged src for {}",
            case.name
        );
        return;
    }
    assert_eq!(specs.len(), 1, "sib specs for {}", case.name);
    assert_eq!(specs[0].glob, exp.glob);
    assert_eq!(specs[0].dest, exp.dest);
    assert!(
        case.staged_rel_src().starts_with(exp.rel_src),
        "staged src for {}",
        case.name
    );
}

/// Every case's staging plan must resolve against the SDK tree (dests
/// inside the workdir, sibling globs non-empty).
fn assert_stage_plan_resolves(case: &Case, sdk_root: &std::path::Path) {
    let files = case
        .staged_files(sdk_root)
        .unwrap_or_else(|e| panic!("staging plan for {}: {e}", case.name));
    assert!(!files.is_empty(), "empty staging plan for {}", case.name);
    for (_, dest) in &files {
        assert!(
            golden_harness::corpus::normalize_rel(dest).is_some(),
            "staging dest escapes workdir for {}: {dest}",
            case.name
        );
    }
}

#[test]
fn corpus_staging_specs_parse() {
    let cases = corpus();
    // Multi-file staging is spec-driven: LayoutDirection/FXG2Runtime
    // use `root:` + `sib:../../basicImage.jpg`; AdvancedStyleClient
    // stages its same-package sibling `.as` sources via `sib:...=dest`.
    for case in &cases {
        assert_case_stage_spec(case);
    }
    let sdk_root = sdk_src_dir();
    for case in &cases {
        assert_stage_plan_resolves(case, &sdk_root);
    }
}

#[test]
fn fuzz_seeds_present() {
    let fuzz = workspace_root().join("fuzz").join("seeds");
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
