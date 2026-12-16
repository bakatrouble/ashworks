//! Corpus staging-spec contract: flag pins per case + plan resolution.
//! Split from `corpus.rs` for the layout line cap.

use golden_harness::corpus::{AssetSpec, Case, corpus, sdk_src_dir};

struct StageSpecExpect {
    root: Option<&'static str>,
    glob: &'static str,
    dest: Option<&'static str>,
    rel_src: &'static str,
}

/// Composite skins (slice 7): `(case, root, sibs)` TSV; `sib:` stages `.mxml`s.
const COMPOSITE_TSV: &str = "graphite-buttonbarlastbuttonskin\tsamples/themes/graphite/src\t\n\
graphite-comboboxbuttonskin\tsamples/themes/graphite/src\t\n\
graphite-hscrollbarskin\tsamples/themes/graphite/src\tHScrollBarThumbSkin.mxml,HScrollBarTrackSkin.mxml,ScrollBarLeftButtonSkin.mxml,ScrollBarRightButtonSkin.mxml\n\
graphite-numericstepperskin\tsamples/themes/graphite/src\tNumericStepperTextInputSkin.mxml,SpinnerDecrementButtonSkin.mxml,SpinnerIncrementButtonSkin.mxml\n\
graphite-panelskin\tsamples/themes/graphite/src\t\n\
graphite-spinnerskin\tsamples/themes/graphite/src\tSpinnerDecrementButtonSkin.mxml,SpinnerIncrementButtonSkin.mxml\n\
graphite-titlewindowskin\tsamples/themes/graphite/src\tTitleWindowCloseButtonSkin.mxml\n\
graphite-vscrollbarskin\tsamples/themes/graphite/src\tScrollBarDownButtonSkin.mxml,ScrollBarUpButtonSkin.mxml,VScrollBarThumbSkin.mxml,VScrollBarTrackSkin.mxml\n\
arcade-hscrollbarskin\tsamples/themes/arcade/src\tHScrollBarThumbSkin.mxml,HScrollBarTrackSkin.mxml,ScrollBarLeftButtonSkin.mxml,ScrollBarRightButtonSkin.mxml\n\
arcade-numericstepperskin\tsamples/themes/arcade/src\tNumericStepperTextInputSkin.mxml,SpinnerDecrButtonSkin.mxml,SpinnerIncrButtonSkin.mxml\n\
arcade-spinnerskin\tsamples/themes/arcade/src\tSpinnerDecrButtonSkin.mxml,SpinnerIncrButtonSkin.mxml\n\
arcade-titlewindowskin\tsamples/themes/arcade/src\tTitleWindowCloseButtonSkin.mxml\n\
arcade-vscrollbarskin\tsamples/themes/arcade/src\tScrollBarDownButtonSkin.mxml,ScrollBarUpButtonSkin.mxml,VScrollBarThumbSkin.mxml,VScrollBarTrackSkin.mxml\n\
arcade-videoplayerscrubbarthumbskin-normal\tsamples/themes/arcade/src\t\n\
cobalt-borderskin\tsamples/themes/cobalt/src\t\n\
cobalt-buttonbarfirstbuttonskin\tsamples/themes/cobalt/src\t\n\
cobalt-checkboxskin\tsamples/themes/cobalt/src\t\n\
cobalt-comboboxskin\tsamples/themes/cobalt/src\tComboBoxButtonSkin.mxml,ComboBoxTextInputSkin.mxml,DefaultItemRenderer.mxml\n\
cobalt-dropdownlistskin\tsamples/themes/cobalt/src\tDefaultItemRenderer.mxml,DropDownListButtonSkin.mxml\n\
cobalt-hscrollbarskin\tsamples/themes/cobalt/src\tHScrollBarThumbSkin.mxml,HScrollBarTrackSkin.mxml,ScrollBarLeftButtonSkin.mxml,ScrollBarRightButtonSkin.mxml\n\
cobalt-numericstepperskin\tsamples/themes/cobalt/src\tNumericStepperTextInputSkin.mxml,SpinnerDecrementButtonSkin.mxml,SpinnerIncrementButtonSkin.mxml\n\
cobalt-spinnerskin\tsamples/themes/cobalt/src\tSpinnerDecrementButtonSkin.mxml,SpinnerIncrementButtonSkin.mxml\n\
cobalt-titlewindowskin\tsamples/themes/cobalt/src\tTitleWindowCloseButtonSkin.mxml\n\
cobalt-vscrollbarskin\tsamples/themes/cobalt/src\tScrollBarDownButtonSkin.mxml,ScrollBarUpButtonSkin.mxml,VScrollBarThumbSkin.mxml,VScrollBarTrackSkin.mxml\n\
";

/// Vendored-binary staging: only the arcade `@Embed` family stages
/// `flex_skins.swf` + `sourcepath:.`. Composites may carry
/// `sourcepath:.` alone (sibling package root / locale sensitivity).
fn assert_case_asset_spec(case: &Case) {
    if case.asset_specs().is_empty() {
        // `.mxml` siblings resolve package-side only under the
        // workdir root; other `sib:` staging needs no sourcepath.
        // Composite leaf cases may carry it too (locale-bundle
        // selection is sourcepath-sensitive on the reference);
        // plain leaf cases carry neither.
        let needs_root = case.sibling_specs().iter().any(|spec| {
            std::path::Path::new(spec.glob)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("mxml"))
        });
        let entries = case.source_path_entries();
        if needs_root {
            assert_eq!(entries, vec!["."], "sourcepath entries for {}", case.name);
        } else if is_composite_case(case.name) {
            assert!(
                entries.is_empty() || entries == vec!["."],
                "sourcepath entries for {}",
                case.name
            );
        } else {
            assert!(
                entries.is_empty(),
                "unexpected sourcepath entries for {}",
                case.name
            );
        }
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

/// Whether `name` is a slice-7 composite case ([`COMPOSITE_TSV`]).
fn is_composite_case(name: &str) -> bool {
    COMPOSITE_TSV.lines().any(|line| {
        line.strip_prefix(name)
            .is_some_and(|rest| rest.starts_with('\t'))
    })
}

/// Composite root/`sib:` pins vs [`COMPOSITE_TSV`]; false if not composite.
fn assert_composite_case_spec(case: &Case) -> bool {
    let Some(line) = COMPOSITE_TSV.lines().find(|line| {
        line.strip_prefix(case.name)
            .is_some_and(|rest| rest.starts_with('\t'))
    }) else {
        return false;
    };
    let mut cols = line.split('\t');
    let _ = cols.next();
    let root = cols
        .next()
        .unwrap_or_else(|| panic!("composite root missing for {}", case.name));
    let sibs = cols.next().unwrap_or("");
    assert_eq!(
        case.stage_root_prefix(),
        Some(root),
        "root prefix for {}",
        case.name
    );
    let specs = case.sibling_specs();
    let want: Vec<&str> = if sibs.is_empty() {
        Vec::new()
    } else {
        sibs.split(',').collect()
    };
    let got: Vec<&str> = specs.iter().map(|spec| spec.glob).collect();
    assert_eq!(got, want, "sib specs for {}", case.name);
    assert!(
        specs.iter().all(|spec| spec.dest.is_none()),
        "sib dests for {}",
        case.name
    );
    let theme = root
        .split('/')
        .nth(2)
        .unwrap_or_else(|| panic!("theme stage root malformed: {root}"));
    assert!(
        case.staged_rel_src()
            .starts_with(&format!("{theme}/skins/")),
        "staged src for {}",
        case.name
    );
    true
}

/// Check one case's declared stage-root and sibling specs.
fn assert_case_stage_spec(case: &Case) {
    assert_case_asset_spec(case);
    if assert_composite_case_spec(case) {
        return;
    }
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
        // Theme leaf skins: `root:` only, package dirs preserved.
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
