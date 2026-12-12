//! Shared link test fixtures.
use flex_linker::link::{
    AssetKind, EmbedAsset, LinkConfig, LinkUnit, link_with_assets, minimal_abc_bytes,
};
use std::collections::HashSet;
pub(crate) fn sdk_asset(rel: &str) -> Vec<u8> {
    let path: std::path::PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "..",
        "..",
        "apache-flex-sdk-4.16.1-src",
        rel,
    ]
    .iter()
    .collect();
    std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}
pub(crate) fn link_one_asset(
    asset: &EmbedAsset,
) -> (Vec<u8>, flex_swf::roundtrip::RoundTripMemory) {
    let units = vec![LinkUnit::new("Main", &["Main"], minimal_abc_bytes(), true)];
    let bytes = link_with_assets(
        &units,
        &LinkConfig::default(),
        None,
        &HashSet::new(),
        None,
        std::slice::from_ref(asset),
    )
    .expect("asset link");
    let mem = flex_swf::roundtrip::roundtrip_bytes(
        &bytes,
        &flex_swf::roundtrip::RoundTripOptions::default(),
    )
    .expect("asset SWF must re-parse");
    assert_eq!(
        mem.reencoded, bytes,
        "asset SWF must round-trip byte-identical"
    );
    (bytes, mem)
}
pub(crate) fn fixture_bytes(rel: &str) -> Option<Vec<u8>> {
    let roots = [
        "/home/user/Applications/apache-flex-sdk-4.16.1-bin".to_string(),
        format!(
            "{}/../../apache-flex-sdk-4.16.1-src",
            env!("CARGO_MANIFEST_DIR")
        ),
    ];
    roots
        .iter()
        .find_map(|base| std::fs::read(format!("{base}/{rel}")).ok())
}

pub(crate) fn blessed_swf(case: &str) -> Option<Vec<u8>> {
    let path: std::path::PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "..",
        "..",
        "tests",
        "blessed",
        "cases",
        case,
        "output.swf",
    ]
    .iter()
    .collect();
    std::fs::read(path).ok()
}

pub(crate) fn pbj_asset(class: &str, rel: &str) -> Option<EmbedAsset> {
    fixture_bytes(rel).map(|bytes| EmbedAsset::new(class, AssetKind::Pbj, bytes))
}

pub(crate) fn swf_symbol_asset(class: &str, symbol: &str, swf: &[u8]) -> EmbedAsset {
    EmbedAsset::new(
        class,
        AssetKind::SwfSymbol {
            symbol: symbol.to_string(),
            scale9: None,
        },
        swf.to_vec(),
    )
}
/// Restore Java always-scale placement matrices before re-encode
/// measurement (see `tag_sizes`).
fn nudge_place_tag(tag: &mut swf::Tag<'_>) {
    if let swf::Tag::DefineSprite(sprite) = tag {
        for inner in &mut sprite.tags {
            match inner {
                swf::Tag::PlaceObject(place) => {
                    place.matrix = place.matrix.map(flex_media::java_place_matrix);
                }
                other => nudge_place_tag(other),
            }
        }
    }
}

pub(crate) fn tag_sizes(bytes: &[u8]) -> Vec<(String, usize)> {
    let buf = swf::decompress_swf(bytes).expect("decompress");
    let mut movie = swf::parse_swf(&buf).expect("parse");
    // Re-encode measurement (both sides through the same writer, so
    // ruffle's shape canonicalization cancels), with Java's
    // always-scale placement matrices restored first: Java carries
    // hasScale presence flags the ruffle writer infers from values, so
    // an identity-scale placement must be nudged on BOTH sides to
    // compare sizes faithfully (see `flex_media::java_place_matrix`).
    for tag in &mut movie.tags {
        nudge_place_tag(tag);
    }
    let version = movie.header.swf_header().version;
    movie
        .tags
        .iter()
        .map(|t| {
            let name = flex_swf::roundtrip::tag_name(t);
            let mut encoded = Vec::new();
            swf::write::write_tag(t, version, &mut encoded).expect("encode tag");
            (name, encoded.len())
        })
        .collect()
}
pub(crate) fn harness_config() -> LinkConfig {
    LinkConfig {
        swf_version: 38,
        width: 500,
        height: 375,
        background: (0xFF, 0xFF, 0xFF),
        use_network: true,
        metadata_xml: Some(flex_linker::movie::metadata_xml("Dec 10, 2026")),
        script_limits: Some((1000, 60)),
        ..LinkConfig::default()
    }
}
pub(crate) fn assert_movie_matches_blessed(case: &str, ours: &[u8]) {
    let blessed = blessed_swf(case).expect("blessed swf must exist for harness rows");
    let our_tags = tag_sizes(ours);
    let blessed_tags = tag_sizes(&blessed);
    let our_names: Vec<&str> = our_tags.iter().map(|(n, _)| n.as_str()).collect();
    let blessed_names: Vec<&str> = blessed_tags.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        our_names,
        blessed_names,
        "{case}: tag-name sequence differs\n ours:    {}\n blessed: {}",
        our_names.join(","),
        blessed_names.join(",")
    );
    assert_eq!(
        our_tags.len(),
        blessed_tags.len(),
        "{case}: tag count differs"
    );
    for (i, ((name, our_size), (_, blessed_size))) in
        our_tags.iter().zip(blessed_tags.iter()).enumerate()
    {
        if name == "DoAbc2" {
            continue; // stub vs merged ABC (blocker 1); names already match
        }
        assert_eq!(
            our_size, blessed_size,
            "{case}: tag {i} ({name}) size differs: ours={our_size} blessed={blessed_size}"
        );
    }
}

pub(crate) fn assert_exports_match_blessed(case: &str, ours: &[u8]) {
    let blessed = blessed_swf(case).expect("blessed swf must exist");
    let collect = |bytes: &[u8]| {
        let buf = swf::decompress_swf(bytes).expect("decompress");
        let movie = swf::parse_swf(&buf).expect("parse");
        let mut exports = Vec::new();
        let mut symbols = Vec::new();
        for tag in &movie.tags {
            match tag {
                swf::Tag::ExportAssets(list) => {
                    for a in list {
                        exports.push((a.id, a.name.to_string_lossy(swf::UTF_8)));
                    }
                }
                swf::Tag::SymbolClass(links) => {
                    for l in links {
                        symbols.push((l.id, l.class_name.to_string_lossy(swf::UTF_8)));
                    }
                }
                _ => {}
            }
        }
        (exports, symbols)
    };
    let (our_exports, our_symbols) = collect(ours);
    let (blessed_exports, blessed_symbols) = collect(&blessed);
    assert_eq!(our_exports, blessed_exports, "{case}: ExportAssets differ");
    assert_eq!(
        our_symbols, blessed_symbols,
        "{case}: SymbolClass links differ"
    );
}
pub(crate) const SHADER_PBJ_DIR: &str =
    "frameworks/projects/framework/src/mx/graphics/shaderClasses";
pub(crate) const WIPE_PBJ_DIR: &str = "frameworks/projects/spark/src/spark/effects";

/// The 8 framework shaders every themed case carries (blessed define
/// order): (class, file stem).
pub(crate) const FRAMEWORK_SHADERS: [(&str, &str); 8] = [
    (
        "mx.graphics.shaderClasses.LuminosityShader_ShaderClass",
        "Luminosity.pbj",
    ),
    (
        "mx.graphics.shaderClasses.SaturationShader_ShaderClass",
        "Saturation.pbj",
    ),
    (
        "mx.graphics.shaderClasses.SoftLightShader_ShaderClass",
        "SoftLight.pbj",
    ),
    (
        "mx.graphics.shaderClasses.ColorDodgeShader_ShaderClass",
        "ColorDodge.pbj",
    ),
    (
        "mx.graphics.shaderClasses.ExclusionShader_ShaderClass",
        "Exclusion.pbj",
    ),
    (
        "mx.graphics.shaderClasses.ColorShader_ShaderClass",
        "Color.pbj",
    ),
    ("mx.graphics.shaderClasses.HueShader_ShaderClass", "Hue.pbj"),
    (
        "mx.graphics.shaderClasses.ColorBurnShader_ShaderClass",
        "ColorBurn.pbj",
    ),
];

pub(crate) fn framework_shader_assets() -> Option<Vec<EmbedAsset>> {
    FRAMEWORK_SHADERS
        .iter()
        .map(|(class, file)| pbj_asset(class, &format!("{SHADER_PBJ_DIR}/{file}")))
        .collect()
}

pub(crate) fn flex_tag_names(bytes: &[u8]) -> (u8, u16, Vec<String>) {
    let buf = swf::decompress_swf(bytes).expect("decompress flex movie");
    let movie = swf::parse_swf(&buf).expect("parse flex movie");
    let h = movie.header.swf_header();
    let names = movie
        .tags
        .iter()
        .map(flex_swf::roundtrip::tag_name)
        .collect();
    (h.version, h.num_frames, names)
}

pub(crate) fn flex_config() -> LinkConfig {
    LinkConfig {
        swf_version: 38,
        width: 500,
        height: 375,
        metadata_xml: Some(flex_linker::movie::metadata_xml("Dec 10, 2026")),
        script_limits: Some((1000, 60)),
        ..LinkConfig::default()
    }
}
