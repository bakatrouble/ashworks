//! Corpus staging-spec contract: `root:`/`sib:`/`asset:`/`sourcepath:`
//! flag pins per case and staging-plan resolution against the SDK
//! tree. Split from `corpus.rs` for the layout line cap (same reason
//! `corpus_stage.rs` was split from `corpus.rs` in `src/`).

use golden_harness::corpus::{AssetSpec, Case, corpus, sdk_src_dir};

struct StageSpecExpect {
    root: Option<&'static str>,
    glob: &'static str,
    dest: Option<&'static str>,
    rel_src: &'static str,
}

/// Check one case's vendored-binary staging (`asset:`/`sourcepath:`):
/// only the arcade `@Embed` family stages the bin-SDK `flex_skins.swf`
/// (absent from the src SDK tree) at the workdir root, plus
/// `sourcepath:.` so leading-slash embed sources resolve there.
fn assert_case_asset_spec(case: &Case) {
    if case.asset_specs().is_empty() {
        assert!(
            case.source_path_entries().is_empty(),
            "unexpected sourcepath entries for {}",
            case.name
        );
        return;
    }
    assert_eq!(
        case.asset_specs(),
        vec![AssetSpec {
            src: "flex_skins.swf",
            dest: "assets/flex_skins.swf",
        }],
        "asset specs for {}",
        case.name
    );
    assert_eq!(
        case.source_path_entries(),
        vec!["."],
        "sourcepath entries for {}",
        case.name
    );
}

/// Check one case's declared stage-root and sibling specs.
fn assert_case_stage_spec(case: &Case) {
    assert_case_asset_spec(case);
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
        | "arcade-videoplayerscrubbartrackskin-normal"
        | "arcade-buttonbarfirstbuttonskin"
        | "arcade-buttonbarlastbuttonskin"
        | "arcade-buttonbarmiddlebuttonskin"
        | "arcade-buttonskin"
        | "arcade-checkboxskin"
        | "arcade-comboboxbuttonskin"
        | "arcade-dropdownlistbuttonskin"
        | "arcade-hscrollbarthumbskin"
        | "arcade-hscrollbartrackskin"
        | "arcade-hsliderthumbskin"
        | "arcade-hslidertrackskin"
        | "arcade-radiobuttonskin"
        | "arcade-scrollbardownbuttonskin"
        | "arcade-scrollbarleftbuttonskin"
        | "arcade-scrollbarrightbuttonskin"
        | "arcade-scrollbarupbuttonskin"
        | "arcade-spinnerdecrbuttonskin"
        | "arcade-spinnerincrbuttonskin"
        | "arcade-tabbarbuttonskin"
        | "arcade-togglebuttonskin"
        | "arcade-videoplayervolumebarthumbskin-fullscreen"
        | "arcade-videoplayervolumebarthumbskin-normal"
        | "arcade-videoplayervolumebartrackskin-fullscreen"
        | "arcade-videoplayervolumebartrackskin-normal"
        | "arcade-vscrollbarthumbskin"
        | "arcade-vscrollbartrackskin"
        | "arcade-vsliderthumbskin"
        | "arcade-vslidertrackskin" => Some(StageSpecExpect {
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
