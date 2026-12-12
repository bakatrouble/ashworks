//! `movie` link tests: bootstrap inference, frame flags and the loader/app
//! frame layouts through the public `movie::{settings, link}` functions.

use std::collections::HashSet;

use mxmlc_cli::movie::link::{MovieLinkInputs, link_movie};
use mxmlc_cli::movie::settings::{infer_bootstrap, parse_frame_flag};
use mxmlc_cli::staging::FrameEntry;

#[test]
fn bootstrap_names_match_reference_loader_shapes() {
    // CSS style-module factory frame.
    let css = infer_bootstrap(
        flex_compiler_core::mime::CSS,
        "",
        "spark_cobalt",
        "spark_cobalt.css",
    );
    assert_eq!(css.app_class, "spark_cobalt");
    assert_eq!(
        css.loader_class.as_deref(),
        Some("spark_cobalt_mx_core_FlexModuleFactory")
    );
    // MXML Application frame.
    let mxml = infer_bootstrap(
        flex_compiler_core::mime::MXML,
        "<s:Application xmlns:s=\"x\"></s:Application>",
        "HelloWorld",
        "HelloWorld.mxml",
    );
    assert_eq!(mxml.app_class, "HelloWorld");
    assert_eq!(
        mxml.loader_class.as_deref(),
        Some("_HelloWorld_mx_managers_SystemManager")
    );
    // MXML component: single frame.
    let component = infer_bootstrap(
        flex_compiler_core::mime::MXML,
        "<mx:Canvas xmlns:mx=\"x\"></mx:Canvas>",
        "RectBasic3",
        "RectBasic3.mxml",
    );
    assert!(component.loader_class.is_none());
    // AS3: single frame.
    let plain = infer_bootstrap(
        flex_compiler_core::mime::AS,
        "package {}",
        "TinyMain",
        "TinyMain.as",
    );
    assert!(plain.loader_class.is_none());
    assert_eq!(plain.app_class, "TinyMain");
}

#[test]
fn frame_flag_splits_label_and_classes() {
    let entry = parse_frame_flag("extra,com.example.One,com.example.Two").expect("entry");
    assert_eq!(entry.label, "extra");
    assert_eq!(entry.classes, vec!["com.example.One", "com.example.Two"]);
    let spaced = parse_frame_flag("extra com.example.One").expect("entry");
    assert_eq!(spaced.label, "extra");
    assert!(parse_frame_flag("   ").is_none());
}

/// Tag-name helper (mirrors the e2e harness probe).
fn tag_names(bytes: &[u8]) -> (u8, u16, Vec<String>) {
    let buf = swf::decompress_swf(bytes).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let names = movie
        .tags
        .iter()
        .map(|tag| {
            format!("{tag:?}")
                .split(['(', '{'])
                .next()
                .unwrap_or("?")
                .trim()
                .to_string()
        })
        .collect();
    (movie.header.version(), movie.header.num_frames(), names)
}

fn link_inputs<'a>(
    units: &'a [flex_linker::LinkUnit],
    bootstrap: &'a flex_linker::FlexBootstrap,
    reachable: &'a HashSet<String>,
) -> MovieLinkInputs<'a> {
    static EMPTY_FRAMEWORK: &[flex_linker::FrameworkScript] = &[];
    static EMPTY_EXTERNS: std::sync::LazyLock<HashSet<String>> =
        std::sync::LazyLock::new(HashSet::new);
    static EMPTY_FRAMES: &[FrameEntry] = &[];
    static EMPTY_RSLS: &[flex_linker::RslLink] = &[];
    MovieLinkInputs {
        units,
        framework: EMPTY_FRAMEWORK,
        externs: &EMPTY_EXTERNS,
        bootstrap,
        extra_frames: EMPTY_FRAMES,
        config: flex_linker::FlexMovieConfig {
            swf_version: 38,
            width_px: 176,
            height_px: 81,
            background: (0, 0, 255),
            metadata_date: Some("Dec 10, 2026".to_string()),
            product_date: Some(0),
            ..flex_linker::FlexMovieConfig::default()
        },
        debug: false,
        reachable,
        rsl_links: EMPTY_RSLS,
    }
}

#[test]
fn single_frame_layout_matches_basic_loader_shape() {
    let units = vec![flex_linker::LinkUnit::new(
        "basicLoader",
        &["basicLoader"],
        flex_linker::minimal_abc_bytes(),
        true,
    )];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = flex_linker::FlexBootstrap::single_frame("basicLoader");
    let bytes = link_movie(link_inputs(&units, &bootstrap, &reachable)).expect("link");
    let (version, frames, names) = tag_names(&bytes);
    assert_eq!((version, frames), (38, 1));
    assert_eq!(
        names,
        vec![
            "FileAttributes",
            "Metadata",
            "ScriptLimits",
            "SetBackgroundColor",
            "ProductInfo",
            "FrameLabel",
            "DoAbc2",
            "SymbolClass",
            "ShowFrame",
        ]
    );
}

#[test]
fn preloaded_layout_splits_loader_and_app_frames() {
    let units = vec![flex_linker::LinkUnit::new(
        "Test",
        &["Test"],
        flex_linker::minimal_abc_bytes(),
        true,
    )];
    let bootstrap =
        flex_linker::FlexBootstrap::preloaded("Test", "_Test_mx_managers_SystemManager");
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bytes = link_movie(link_inputs(&units, &bootstrap, &reachable)).expect("link");
    let (_, frames, names) = tag_names(&bytes);
    assert_eq!(frames, 2);
    assert_eq!(
        names,
        vec![
            "FileAttributes",
            "Metadata",
            "ScriptLimits",
            "SetBackgroundColor",
            "ProductInfo",
            "FrameLabel",
            "DoAbc2",
            "SymbolClass",
            "ShowFrame",
            "FrameLabel",
            "DoAbc2",
            "ShowFrame",
        ]
    );
    // Frame 2 carries the merged app ABC under `frame2` (no empty
    // frame-2 `SymbolClass`: the reference binds assets only there).
    let buf = swf::decompress_swf(&bytes[..]).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let doabcs: Vec<String> = movie
        .tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::DoAbc2(d) => Some(String::from_utf8_lossy(d.name.as_bytes()).into_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(doabcs, vec!["frame1", "frame2"]);
}

#[test]
fn ghost_reference_still_fails_like_linker_exception() {
    let mut unit =
        flex_linker::LinkUnit::new("Test", &["Test"], flex_linker::minimal_abc_bytes(), true);
    unit.references.push("ghost.Def".to_string());
    let bootstrap = flex_linker::FlexBootstrap::single_frame("Test");
    let reachable: HashSet<String> = std::slice::from_ref(&unit)
        .iter()
        .map(|u| u.name.clone())
        .collect();
    let err = link_movie(link_inputs(
        std::slice::from_ref(&unit),
        &bootstrap,
        &reachable,
    ))
    .expect_err("ghost must fail");
    assert!(matches!(err, flex_linker::LinkError::UndefinedSymbol(_)));
}
