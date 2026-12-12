//! Flex movie link tests.
use crate::link_common::{flex_config, flex_tag_names};
use flex_linker::link::{
    AssetKind, EmbedAsset, FlexBootstrap, LinkError, LinkUnit, link_flex_movie, minimal_abc_bytes,
    swc_binary_asset_map,
};
use std::collections::HashSet;
#[test]
fn flex_movie_single_frame_matches_blessed_order() {
    // basicLoader shape: one frame, blue stage, no assets.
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

#[test]
fn flex_movie_preloaded_frame_split_matches_blessed_order() {
    // ant-test-app skeleton: loader frame + app frame with one binary.
    let loader = LinkUnit::new(
        "_Test_mx_managers_SystemManager",
        &["_Test_mx_managers_SystemManager"],
        minimal_abc_bytes(),
        false,
    );
    let mut app = LinkUnit::new("Test", &["Test"], minimal_abc_bytes(), true);
    app.inherits
        .push("_Test_mx_managers_SystemManager".to_string());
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
            "DefineBinaryData",
            "ExportAssets",
            "DoAbc2",
            "SymbolClass",
            "ShowFrame",
        ]
    );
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
    u.references.push("ghost.Def".to_string());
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
    let roots = [
        "/home/user/Applications/apache-flex-sdk-4.16.1-bin".to_string(),
        format!(
            "{}/../../apache-flex-sdk-4.16.1-src",
            env!("CARGO_MANIFEST_DIR")
        ),
    ];
    let path = roots.iter().find_map(|base| {
        let p = std::path::PathBuf::from(format!("{base}/frameworks/libs/framework.swc"));
        p.is_file().then_some(p)
    });
    let Some(path) = path else {
        eprintln!("skip: framework.swc absent");
        return;
    };
    let map = swc_binary_asset_map(&path).expect("parse framework.swc");
    assert_eq!(map.len(), 9, "nine shader binaries, got {}", map.len());
    for class in [
        "mx.graphics.shaderClasses.LuminosityShader_ShaderClass",
        "mx.graphics.shaderClasses.LuminosityMaskShader_ShaderClass",
        "mx.graphics.shaderClasses.HueShader_ShaderClass",
    ] {
        let payload = map.get(class).unwrap_or_else(|| panic!("missing {class}"));
        assert!(!payload.is_empty(), "{class} payload empty");
    }
    // Payloads are the same bytes the PBJ staging links (spot check:
    // Luminosity is the largest at 1270 bytes).
    assert_eq!(
        map["mx.graphics.shaderClasses.LuminosityShader_ShaderClass"].len(),
        1270
    );
}
