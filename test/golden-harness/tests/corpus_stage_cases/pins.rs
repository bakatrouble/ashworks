//! Composite-skin staging pins (`COMPOSITE_TSV`), split from
//! `corpus_stage.rs` for the layout line cap.

use golden_harness::corpus::Case;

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
arcade-comboboxskin\tsamples/themes/arcade/src\tComboBoxButtonSkin.mxml,ComboBoxTextInputSkin.mxml,DefaultItemRenderer.mxml\n\
arcade-defaultbuttonskin\tsamples/themes/arcade/src\tButtonSkin.mxml\n\
arcade-dropdownlistskin\tsamples/themes/arcade/src\tDefaultItemRenderer.mxml,DropDownListButtonSkin.mxml\n\
arcade-hsliderskin\tsamples/themes/arcade/src\tHSliderThumbSkin.mxml,HSliderTrackSkin.mxml\n\
arcade-listskin\tsamples/themes/arcade/src\tDefaultItemRenderer.mxml\n\
arcade-tabbarskin\tsamples/themes/arcade/src\tTabBarButtonSkin.mxml\n\
arcade-vsliderskin\tsamples/themes/arcade/src\tVSliderThumbSkin.mxml,VSliderTrackSkin.mxml\n\
arcade-videoplayerscrubbarskin-fullscreen\tsamples/themes/arcade/src\t../normal/VideoPlayerScrubBarThumbSkin.mxml,../normal/VideoPlayerScrubBarTrackSkin.mxml\n\
arcade-videoplayerscrubbarskin-normal\tsamples/themes/arcade/src\tVideoPlayerScrubBarThumbSkin.mxml,VideoPlayerScrubBarTrackSkin.mxml\n\
cobalt-buttonbarskin\tsamples/themes/cobalt/src\tButtonBarFirstButtonSkin.mxml,ButtonBarLastButtonSkin.mxml,ButtonBarMiddleButtonSkin.mxml\n\
cobalt-defaultbuttonskin\tsamples/themes/cobalt/src\tButtonSkin.mxml\n\
cobalt-hsliderskin\tsamples/themes/cobalt/src\tHSliderThumbSkin.mxml,HSliderTrackSkin.mxml\n\
cobalt-tabbarskin\tsamples/themes/cobalt/src\tTabBarButtonSkin.mxml\n\
cobalt-vsliderskin\tsamples/themes/cobalt/src\tVSliderThumbSkin.mxml,VSliderTrackSkin.mxml\n\
cobalt-videoplayerfullscreenscrubbarskin-fullscreen\tsamples/themes/cobalt/src\tVideoPlayerFullScreenScrubBarThumbSkin.mxml,VideoPlayerFullScreenScrubBarTrackSkin.mxml\n\
cobalt-videoplayerfullscreenvolumebarskin-fullscreen\tsamples/themes/cobalt/src\tVideoPlayerFullScreenVolumeBarMuteButtonSkin.mxml,VideoPlayerFullScreenVolumeBarThumbSkin.mxml,VideoPlayerFullScreenVolumeBarTrackSkin.mxml\n\
cobalt-videoplayerscrubbarskin-normal\tsamples/themes/cobalt/src\tVideoPlayerScrubBarThumbSkin.mxml,VideoPlayerScrubBarTrackSkin.mxml\n\
cobalt-videoplayervolumebarskin-normal\tsamples/themes/cobalt/src\tVideoPlayerVolumeBarMuteButtonSkin.mxml,VideoPlayerVolumeBarThumbSkin.mxml,VideoPlayerVolumeBarTrackSkin.mxml\n\
graphite-buttonbarskin\tsamples/themes/graphite/src\tButtonBarFirstButtonSkin.mxml,ButtonBarLastButtonSkin.mxml,ButtonBarMiddleButtonSkin.mxml\n\
graphite-comboboxskin\tsamples/themes/graphite/src\tComboBoxButtonSkin.mxml,ComboBoxTextInputSkin.mxml,DefaultItemRenderer.mxml\n\
graphite-defaultbuttonskin\tsamples/themes/graphite/src\tButtonSkin.mxml\n\
graphite-dropdownlistskin\tsamples/themes/graphite/src\tDefaultItemRenderer.mxml,DropDownListButtonSkin.mxml\n\
graphite-hsliderskin\tsamples/themes/graphite/src\tHSliderThumbSkin.mxml,HSliderTrackSkin.mxml\n\
graphite-listskin\tsamples/themes/graphite/src\tDefaultItemRenderer.mxml\n\
graphite-tabbarskin\tsamples/themes/graphite/src\tTabBarButtonSkin.mxml\n\
graphite-vsliderskin\tsamples/themes/graphite/src\tVSliderThumbSkin.mxml,VSliderTrackSkin.mxml\n\
graphite-scrubbarskin-fullscreen\tsamples/themes/graphite/src\t../normal/ScrubBarThumbSkin.mxml,../normal/ScrubBarTrackSkin.mxml\n\
graphite-volumebarskin-fullscreen\tsamples/themes/graphite/src\tMuteButtonSkin.mxml,../normal/VolumeBarThumbSkin.mxml,../normal/VolumeBarTrackSkin.mxml\n\
graphite-scrubbarskin-normal\tsamples/themes/graphite/src\tScrubBarThumbSkin.mxml,ScrubBarTrackSkin.mxml\n\
graphite-volumebarskin-normal\tsamples/themes/graphite/src\tMuteButtonSkin.mxml,VolumeBarThumbSkin.mxml,VolumeBarTrackSkin.mxml\n\
";

/// Whether `name` is a slice-7 composite case ([`COMPOSITE_TSV`]).
pub(super) fn is_composite_case(name: &str) -> bool {
    COMPOSITE_TSV.lines().any(|line| {
        line.strip_prefix(name)
            .is_some_and(|rest| rest.starts_with('\t'))
    })
}

/// Composite root/`sib:` pins vs [`COMPOSITE_TSV`]; false if not composite.
pub(super) fn assert_composite_case_spec(case: &Case) -> bool {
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
