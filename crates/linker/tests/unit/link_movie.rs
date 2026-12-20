//! Flex movie link tests.
use crate::link_common::{flex_config, flex_tag_names};
use flex_linker::link::{
    AssetKind, EmbedAsset, FlexBootstrap, LinkError, LinkUnit, link_flex_movie, minimal_abc_bytes,
    swc_binary_asset_map,
};
use std::collections::HashSet;

fn doabc_names(bytes: &[u8]) -> Vec<String> {
    let buf = swf::decompress_swf(bytes).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    movie
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DoAbc2(d) => Some(d.name.to_string_lossy(swf::UTF_8)),
            _ => None,
        })
        .collect()
}

#[test]
fn flex_movie_abc_names_follow_frame_index() {
    // Merged frame ABCs are named `"frame" + (i + 1)` (internal tag
    // name contract, consistent producer/consumer), independent of
    // the frame label.
    let main = LinkUnit::new("Main", &["Main"], minimal_abc_bytes(), true);
    let single = link_flex_movie(
        &[main],
        &flex_config(),
        None,
        &HashSet::new(),
        None,
        &[],
        &FlexBootstrap::single_frame("Main"),
    )
    .expect("single-frame link");
    assert_eq!(doabc_names(&single), vec!["frame1"]);

    let mut loader = LinkUnit::new("Loader", &["Loader"], minimal_abc_bytes(), false);
    let mut app = LinkUnit::new("Main", &["Main"], minimal_abc_bytes(), true);
    app.inherits.push(flex_ids::QName::parse_any("Loader"));
    loader.references.push(flex_ids::QName::parse_any("Main"));
    let preloaded = link_flex_movie(
        &[loader, app],
        &flex_config(),
        None,
        &HashSet::new(),
        None,
        &[],
        &FlexBootstrap::preloaded("Main", "Loader"),
    )
    .expect("preloaded link");
    // Frame 1 is the loader (`frame1`), frame 2 the app (`frame2`); the
    // labels `Loader`/`Main` do not enter the name.
    assert_eq!(doabc_names(&preloaded), vec!["frame1", "frame2"]);
}

#[test]
fn flex_movie_single_frame_layout_is_structurally_sound() {
    // basicLoader shape: one frame, blue stage, no assets. Assert the
    // layout that matters (header group before frame content, frame
    // ends at ShowFrame), not the incidental full tag sequence.
    let units = vec![LinkUnit::new(
        "basicLoader",
        &["basicLoader"],
        minimal_abc_bytes(),
        true,
    )];
    let bytes = link_flex_movie(
        &units,
        &flex_config(),
        None,
        &HashSet::new(),
        None,
        &[],
        &FlexBootstrap::single_frame("basicLoader"),
    )
    .expect("flex single-frame link");
    let (version, frames, names) = flex_tag_names(&bytes);
    assert_eq!((version, frames), (38, 1));
    for want in [
        "FileAttributes",
        "Metadata",
        "ScriptLimits",
        "SetBackgroundColor",
        "ProductInfo",
        "FrameLabel",
        "DoAbc2",
        "SymbolClass",
        "ShowFrame",
    ] {
        assert_eq!(names.iter().filter(|n| *n == want).count(), 1, "tag {want}");
    }
    let pos = |want: &str| names.iter().position(|n| n == want).expect("present");
    for header_tag in [
        "FileAttributes",
        "Metadata",
        "ScriptLimits",
        "SetBackgroundColor",
        "ProductInfo",
    ] {
        assert!(
            pos(header_tag) < pos("DoAbc2"),
            "{header_tag} before DoAbc2: {names:?}"
        );
    }
    assert!(pos("FrameLabel") < pos("DoAbc2"), "{names:?}");
    assert!(pos("DoAbc2") < pos("SymbolClass"), "{names:?}");
    assert_eq!(
        names.last().map(String::as_str),
        Some("ShowFrame"),
        "{names:?}"
    );
    // Root binds character id 0 on the single frame.
    let buf = swf::decompress_swf(&bytes[..]).unwrap();
    let movie = swf::parse_swf(&buf).unwrap();
    let symbols = movie
        .tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::SymbolClass(links) => Some(links),
            _ => None,
        })
        .expect("SymbolClass");
    assert_eq!(symbols.len(), 1);
    assert_eq!(symbols[0].id, 0);
    assert_eq!(symbols[0].class_name.as_bytes(), b"basicLoader");
}

/// Frame split at two ShowFrames; second frame defines/exports its
/// binary before its ABC (define-before-use topology).
fn assert_second_frame_topology(names: &[String]) {
    let shows: Vec<usize> = names
        .iter()
        .enumerate()
        .filter(|(_, n)| *n == "ShowFrame")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(shows.len(), 2, "{names:?}");
    assert_eq!(
        names.last().map(String::as_str),
        Some("ShowFrame"),
        "{names:?}"
    );
    let second = &names[shows[0] + 1..];
    let pos = |want: &str| second.iter().position(|n| n == want).expect("present");
    for want in [
        "FrameLabel",
        "DefineBinaryData",
        "ExportAssets",
        "DoAbc2",
        "SymbolClass",
    ] {
        assert!(
            second.contains(&want.to_string()),
            "second frame missing {want}: {names:?}"
        );
    }
    assert!(pos("DefineBinaryData") < pos("ExportAssets"), "{names:?}");
    assert!(pos("ExportAssets") < pos("DoAbc2"), "{names:?}");
    assert!(pos("DoAbc2") < pos("SymbolClass"), "{names:?}");
}

#[test]
fn flex_movie_preloaded_frame_split_is_structurally_sound() {
    // ant-test-app skeleton: loader frame + app frame with one binary.
    let loader = LinkUnit::new(
        "_Test_mx_managers_SystemManager",
        &["_Test_mx_managers_SystemManager"],
        minimal_abc_bytes(),
        false,
    );
    let mut app = LinkUnit::new("Test", &["Test"], minimal_abc_bytes(), true);
    app.inherits.push(flex_ids::QName::parse_any(
        "_Test_mx_managers_SystemManager",
    ));
    let units = vec![loader, app];
    let assets = vec![EmbedAsset::new(
        "mx.graphics.shaderClasses.LuminosityShader_ShaderClass",
        AssetKind::Binary,
        vec![1, 2, 3],
    )];
    let bytes = link_flex_movie(
        &units,
        &flex_config(),
        None,
        &HashSet::new(),
        None,
        &assets,
        &FlexBootstrap::preloaded("Test", "_Test_mx_managers_SystemManager"),
    )
    .expect("flex preloaded link");
    let (_, frames, names) = flex_tag_names(&bytes);
    assert_eq!(frames, 2);
    assert_second_frame_topology(&names);
    // Frame 2 exports the binary and symbol-binds it; the root (id 0)
    // lives on frame 1 only.
    let buf = swf::decompress_swf(&bytes[..]).unwrap();
    let movie = swf::parse_swf(&buf).unwrap();
    let exports = movie
        .tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::ExportAssets(e) => Some(e),
            _ => None,
        })
        .expect("ExportAssets");
    assert_eq!(exports.len(), 1);
    assert_eq!(exports[0].id, 1);
    let symbol_frames: Vec<&Vec<swf::SymbolClassLink<'_>>> = movie
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::SymbolClass(links) => Some(links),
            _ => None,
        })
        .collect();
    assert_eq!(symbol_frames.len(), 2);
    assert_eq!(symbol_frames[0].len(), 1);
    assert_eq!(symbol_frames[0][0].id, 0);
    assert_eq!(
        symbol_frames[0][0].class_name.as_bytes(),
        b"_Test_mx_managers_SystemManager"
    );
    assert_eq!(symbol_frames[1].len(), 1, "frame 2 carries no id-0 root");
    assert_eq!(symbol_frames[1][0].id, 1);
}

#[test]
fn flex_movie_missing_frame_class_is_not_silent() {
    // A unit referencing a ghost still fails (frame classes are not
    // auto-created).
    let mut u = LinkUnit::new("Test", &["Test"], minimal_abc_bytes(), true);
    u.references.push(flex_ids::QName::parse_any("ghost.Def"));
    let err = link_flex_movie(
        &[u],
        &flex_config(),
        None,
        &HashSet::new(),
        None,
        &[],
        &FlexBootstrap::single_frame("Test"),
    )
    .expect_err("ghost reference must fail");
    assert!(matches!(err, LinkError::UndefinedSymbol(_)));
}

#[test]
fn swc_binary_asset_map_joins_symbols_to_payloads() {
    // Real framework.swc (same fixture roots as the asset-block tests):
    // the 9 shader binaries keyed by their `_ShaderClass` names.
    let mut roots = Vec::new();
    if let Some(home) = golden_harness::reference_sdk::reference_sdk_home() {
        roots.push(home);
    }
    roots.push(golden_harness::corpus::sdk_src_dir());
    let path = roots.iter().find_map(|base| {
        let p = base.join("frameworks/libs/framework.swc");
        p.is_file().then_some(p)
    });
    let Some(path) = golden_harness::reference_sdk::or_skip(path, "flex-linker link_movie") else {
        return;
    };
    let map = swc_binary_asset_map(&path).expect("parse framework.swc");
    assert_eq!(map.len(), 9, "nine shader binaries, got {}", map.len());
    // Join correctness: every bound payload is non-empty and keyed by
    // a shader class name (wrong-id joins would miss keys here).
    assert!(
        map.keys().all(|k| k.ends_with("_ShaderClass")),
        "{:?}",
        map.keys().collect::<Vec<_>>()
    );
    assert!(map.values().all(|v| !v.is_empty()), "empty shader payload");
    for class in [
        "mx.graphics.shaderClasses.LuminosityShader_ShaderClass",
        "mx.graphics.shaderClasses.LuminosityMaskShader_ShaderClass",
        "mx.graphics.shaderClasses.HueShader_ShaderClass",
    ] {
        let payload = map.get(class).unwrap_or_else(|| panic!("missing {class}"));
        assert!(!payload.is_empty(), "{class} payload empty");
    }
    // Retained exact size: 1270 is the external framework.swc fixture
    // payload length — a wrong SymbolClass join gives a different size.
    assert_eq!(
        map["mx.graphics.shaderClasses.LuminosityShader_ShaderClass"].len(),
        1270
    );
}
