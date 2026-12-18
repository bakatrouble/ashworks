//! Shared link test fixtures.
use flex_linker::link::{
    AssetKind, EmbedAsset, LinkConfig, LinkUnit, link_with_assets, minimal_abc_bytes,
};
use std::collections::HashSet;
pub(crate) fn sdk_asset(rel: &str) -> Vec<u8> {
    let path: std::path::PathBuf = {
        let mut path = crate::manifest_dir();
        path.push("..");
        path.push("..");
        path.push("apache-flex-sdk-4.16.1-src");
        path.push(rel);
        path
    };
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
            crate::manifest_dir().display()
        ),
    ];
    roots
        .iter()
        .find_map(|base| std::fs::read(format!("{base}/{rel}")).ok())
}

pub(crate) fn blessed_swf(case: &str) -> Option<Vec<u8>> {
    let path: std::path::PathBuf = {
        let mut path = crate::manifest_dir();
        path.push("..");
        path.push("..");
        path.push("tests");
        path.push("blessed");
        path.push("cases");
        path.push(case);
        path.push("output.swf");
        path
    };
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
pub(crate) fn tag_sizes(bytes: &[u8]) -> Vec<(String, usize)> {
    let buf = swf::decompress_swf(bytes).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    // Re-encode measurement (both sides through the same writer, so
    // ruffle's shape canonicalization cancels).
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
/// Sort each maximal consecutive run of `Define*` tags by
/// `(name, size)`: character definition order is not observable
/// (characters bind by id, exports/symbols by name), and the
/// linker now emits definitions in declaration order instead of
/// the reference HashMap walk (phase-out; batch 1/2). Non-define
/// tag order stays exact, and a missing/extra/resized definition
/// still diverges after sorting.
fn sort_define_runs(tags: &mut [(String, usize)]) {
    let mut i = 0;
    while i < tags.len() {
        if tags[i].0.starts_with("Define") {
            let mut j = i + 1;
            while j < tags.len() && tags[j].0.starts_with("Define") {
                j += 1;
            }
            tags[i..j].sort();
            i = j;
        } else {
            i += 1;
        }
    }
}

/// Mask whole digit segments in `_class_embed_css_…` generated
/// names (§5.4): naming-hash segments differ by producer by
/// design; the symbol stem stays exact.
pub(crate) fn mask_embed_name(name: &str) -> String {
    if !name.starts_with("_class_embed_css_") {
        return name.to_string();
    }
    name.split('_')
        .map(|seg| {
            if !seg.is_empty() && seg.bytes().all(|b| b.is_ascii_digit()) {
                "<HASH>".to_string()
            } else {
                seg.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("_")
}

pub(crate) fn assert_movie_matches_blessed(case: &str, ours: &[u8]) {
    let blessed = blessed_swf(case).expect("blessed swf must exist for harness rows");
    let mut our_tags = tag_sizes(ours);
    let mut blessed_tags = tag_sizes(&blessed);
    sort_define_runs(&mut our_tags);
    sort_define_runs(&mut blessed_tags);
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
    // SymbolClass payloads compare with embed hash segments
    // masked (§5.4): entry multisets must agree exactly, so the
    // size assert below skips SymbolClass (digit lengths move
    // the payload size by design).
    let symbol_entries = |bytes: &[u8]| {
        let buf = swf::decompress_swf(bytes).expect("decompress");
        let movie = swf::parse_swf(&buf).expect("parse");
        let mut entries: Vec<(u16, String)> = Vec::new();
        for tag in &movie.tags {
            if let swf::Tag::SymbolClass(links) = tag {
                for l in links {
                    entries.push((
                        l.id,
                        mask_embed_name(&l.class_name.to_string_lossy(swf::UTF_8)),
                    ));
                }
            }
        }
        entries.sort_unstable();
        entries
    };
    assert_eq!(
        symbol_entries(ours),
        symbol_entries(&blessed),
        "{case}: SymbolClass entries differ (embed hash segments masked)"
    );
    for (i, ((name, our_size), (_, blessed_size))) in
        our_tags.iter().zip(blessed_tags.iter()).enumerate()
    {
        if name == "DoAbc2" || name == "SymbolClass" {
            continue; // stub vs merged ABC (blocker 1); SymbolClass covered above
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
    // Export/SymbolClass order follows definition (declaration)
    // order now, not the reference hash walk: compare the bound
    // name multisets and id sets. Payload identity per character
    // is covered by the `(name, size)` tag comparison above.
    let names_of = |list: &[(u16, String)]| {
        let mut names: Vec<String> = list.iter().map(|(_, n)| mask_embed_name(n)).collect();
        names.sort_unstable();
        names
    };
    let ids_of = |list: &[(u16, String)]| {
        let mut ids: Vec<u16> = list.iter().map(|(i, _)| *i).collect();
        ids.sort_unstable();
        ids
    };
    assert_eq!(
        names_of(&our_exports),
        names_of(&blessed_exports),
        "{case}: ExportAssets names differ"
    );
    assert_eq!(
        ids_of(&our_exports),
        ids_of(&blessed_exports),
        "{case}: ExportAssets id sets differ"
    );
    assert_eq!(
        names_of(&our_symbols),
        names_of(&blessed_symbols),
        "{case}: SymbolClass names differ"
    );
    assert_eq!(
        ids_of(&our_symbols),
        ids_of(&blessed_symbols),
        "{case}: SymbolClass id sets differ"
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
