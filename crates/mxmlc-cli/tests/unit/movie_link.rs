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
    // AS root extending ModuleBase (resource-module shape): factory frame.
    let module = infer_bootstrap(
        flex_compiler_core::mime::AS,
        "package { import mx.modules.ModuleBase; public class GeneratedResourceModule1 extends ModuleBase {} }",
        "GeneratedResourceModule1",
        "GeneratedResourceModule1.as",
    );
    assert_eq!(module.app_class, "GeneratedResourceModule1");
    assert_eq!(
        module.loader_class.as_deref(),
        Some("GeneratedResourceModule1_mx_core_FlexModuleFactory")
    );
    // Qualified extends without import also takes the factory branch.
    let qualified = infer_bootstrap(
        flex_compiler_core::mime::AS,
        "package { public class M extends mx.modules.ModuleBase {} }",
        "M",
        "M.as",
    );
    assert_eq!(
        qualified.loader_class.as_deref(),
        Some("M_mx_core_FlexModuleFactory")
    );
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
        optimize: true,
        reachable,
        rsl_links: EMPTY_RSLS,
        keep_metadata: Vec::new(),
        registration_records: &[],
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

/// Merged frame ABC metadata names for one linked movie.
fn merged_metadata_names(
    framework: &[flex_linker::FrameworkScript],
    user_keep: Vec<String>,
) -> Vec<String> {
    let abc = flex_compiler_core::abc_emit::emit_source_abc(
        "package { public class T { [Bindable] public var x:int; public function T() {} } }",
    )
    .expect("unit emits");
    let units = vec![flex_linker::LinkUnit::new("T", &["T"], abc, true)];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = flex_linker::FlexBootstrap::single_frame("T");
    let inputs = MovieLinkInputs {
        framework,
        keep_metadata: user_keep,
        ..link_inputs(&units, &bootstrap, &reachable)
    };
    let bytes = link_movie(inputs).expect("link");
    let buf = swf::decompress_swf(&bytes[..]).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let mut names = Vec::new();
    for tag in &movie.tags {
        if let swf::Tag::DoAbc2(d) = tag {
            let abc = abc::structured::decode_abc(d.data).expect("merged decode");
            for entry in &abc.metadata {
                names.push(
                    abc.pool
                        .strings
                        .get(entry.name as usize)
                        .map_or_else(String::new, |b| String::from_utf8_lossy(b).into_owned()),
                );
            }
        }
    }
    names
}

fn framework_with_metadata(names: &[&str]) -> flex_linker::FrameworkScript {
    flex_linker::FrameworkScript {
        script_name: "lib/W".to_string(),
        swc_location: "fw.swc".to_string(),
        linkage: flex_swc::Linkage::Library,
        defs: vec!["lib.W".to_string()],
        deps: Vec::new(),
        abc: flex_linker::minimal_abc_bytes(),
        pres: Vec::new(),
        deps_insertion: Vec::new(),
        library_metadata: names.iter().map(ToString::to_string).collect(),
    }
}

#[test]
fn postlink_keep_set_is_user_union_linked_libraries() {
    // No linked library keep list and no user names: stripped, even
    // though `Bindable` is a DefaultAS3Metadata name (the reference
    // PostLink(LinkerConfiguration) path never adds the defaults).
    let bare = [framework_with_metadata(&[])];
    assert!(
        merged_metadata_names(&bare, Vec::new()).is_empty(),
        "no keep source must strip Bindable"
    );
    // Linked library catalog names join the keep set.
    let linked = [framework_with_metadata(&["Bindable"])];
    assert_eq!(
        merged_metadata_names(&linked, Vec::new()),
        vec!["Bindable".to_string()]
    );
    // The user's -compiler.keep-as3-metadata names join too.
    let user = vec!["Bindable".to_string()];
    assert_eq!(
        merged_metadata_names(&bare, user),
        vec!["Bindable".to_string()]
    );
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

/// §3: synthetic timeline registration records move onto the app
/// frame as `SymbolClass` links + unmerged `DoAbc2`, with the
/// document class as the id-0 root (never an extra ABC).
#[test]
fn timeline_registration_records_emit_links_and_root() {
    use flex_linker::{DocumentRegistration, RegistrationRecord, SymbolRegistration};
    let abc = flex_compiler_core::abc_emit::emit_source_abc(
        "package { public class T { public function T() {} } }",
    )
    .expect("unit emits");
    let units = vec![flex_linker::LinkUnit::new("T", &["T"], abc, true)];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = flex_linker::FlexBootstrap::single_frame("T");
    let records = vec![
        RegistrationRecord::Symbol(SymbolRegistration {
            class_name: "Widget".to_string(),
            char_id: 101,
            abc: vec![0x10, 0x20],
        }),
        RegistrationRecord::Document(DocumentRegistration {
            class_name: "RegPkg_fla.MainTimeline".to_string(),
            char_id: 0,
            abc: vec![0x99, 0x88],
        }),
    ];
    let inputs = MovieLinkInputs {
        registration_records: &records,
        ..link_inputs(&units, &bootstrap, &reachable)
    };
    let bytes = link_movie(inputs).expect("link");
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
    assert_eq!(doabcs, vec!["frame1", "Widget"]);
    let links: Vec<(u16, String)> = movie
        .tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::SymbolClass(s) => Some(
                s.iter()
                    .map(|l| {
                        (
                            l.id,
                            String::from_utf8_lossy(l.class_name.as_bytes()).into_owned(),
                        )
                    })
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(
        links,
        vec![
            (101, "Widget".to_string()),
            (0, "RegPkg_fla.MainTimeline".to_string()),
        ]
    );
}
