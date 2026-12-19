//! Core link unit tests.
use flex_linker::link::{
    LinkConfig, LinkError, LinkUnit, NoopPostLink, format_symbol_class_name, link, link_console,
    link_with_framework, minimal_abc_bytes,
};
use std::collections::HashSet;
fn fixture_units() -> Vec<LinkUnit> {
    vec![LinkUnit::new("Main", &["Main"], minimal_abc_bytes(), true)]
}
#[test]
fn stub_link_produces_loadable_swf() {
    // One minimal fixture: single root unit → parseable SWF with the
    // SimpleMovie tag order (flex-swf re-parse = "loadable" gate).
    let units = fixture_units();
    let config = LinkConfig::default();
    let bytes = link(&units, &config, None, &HashSet::new(), None).unwrap();
    assert!(!bytes.is_empty());
    let mem = flex_swf::roundtrip::roundtrip_bytes(
        &bytes,
        &flex_swf::roundtrip::RoundTripOptions::default(),
    )
    .expect("linked SWF must re-parse");
    // `frameworks/flex-config.xml:28` is the SDK's default `-swf-version`.
    assert_eq!(mem.version, flex_linker::DEFAULT_SWF_VERSION);
    let names = mem.tag_names.join(",");
    for want in [
        "FileAttributes",
        "SetBackgroundColor",
        "ProductInfo",
        "SymbolClass",
        "DoAbc2",
        "ShowFrame",
    ] {
        assert!(names.contains(want), "missing {want} in {names}");
    }
}

#[test]
fn default_config_uses_sdk_defaults() {
    // Rule-derived literals (not the port's own constants): the shipped
    // mxmlc defaults are `flex-config.xml:28` (`<swf-version>38`, overriding
    // the `DefaultsConfigurator.java:125` / `Configuration.java:1829`
    // fallback `14`), `DefaultsConfigurator.java:169-170` + field defaults
    // `Configuration.java:657-658` (500x375), `:165` + `Configuration.java:565`
    // (24 fps), `:166` white background (overriding `Configuration.java:539`
    // `0x50727E`), and the `:144,155-156` "true" list (`lazy-init`,
    // `use-network`; also `flex-config.xml:436`).
    let config = LinkConfig::default();
    assert_eq!(config.swf_version, 38);
    assert_eq!(config.width, 500);
    assert_eq!(config.height, 375);
    assert_eq!(config.frame_rate, 24.0);
    assert_eq!(config.background, (0xFF, 0xFF, 0xFF));
    assert!(config.use_network);
    assert!(config.lazy_init);
}

#[test]
fn undefined_reference_fails_like_linker_exception() {
    let mut u = LinkUnit::new("Main", &["Main"], minimal_abc_bytes(), true);
    u.references
        .push(flex_ids::QName::parse_any("mx.controls:Button"));
    let err = link(&[u], &LinkConfig::default(), None, &HashSet::new(), None)
        .expect_err("must fail on unresolved symbol");
    assert!(matches!(err, LinkError::UndefinedSymbol(_)));
}

#[test]
fn swc_group_satisfies_reference() {
    // Synthetic SWC: catalog with one def, group lookup satisfies the
    // unit's reference (first-SWC-wins path).
    use std::io::{Cursor, Write};
    let catalog = r#"<?xml version="1.0"?><swc><versions><swc version="1.2"/><flex version="4.16.1" build="0"/></versions><features><feature-script-deps/></features><libraries><library path="library.swf"><script name="mx/controls/Button" mod="0"><def id="mx.controls:Button"/></script></library></libraries></swc>"#;
    let mut buf = Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default();
        w.start_file("catalog.xml", opts).unwrap();
        w.write_all(catalog.as_bytes()).unwrap();
        w.finish().unwrap();
    }
    let dir = std::env::temp_dir().join("flex_linker_spike");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("link-spike.swc");
    std::fs::write(&path, buf.into_inner()).unwrap();
    let mut cache = flex_swc::SwcCache::new();
    let locs = cache.load_path(&path).unwrap();
    let group = flex_swc::SwcGroup::from_cache(&cache, &locs);
    assert!(group.lookup_def("mx.controls:Button").is_some());

    let mut u = LinkUnit::new("Main", &["Main"], minimal_abc_bytes(), true);
    u.references
        .push(flex_ids::QName::parse_any("mx.controls:Button"));
    let bytes = link(
        &[u],
        &LinkConfig::default(),
        Some(&group),
        &HashSet::new(),
        Some(&NoopPostLink),
    )
    .unwrap();
    assert!(!bytes.is_empty());
    std::fs::remove_file(&path).ok();
}

#[test]
fn cycle_is_an_error() {
    let mut a = LinkUnit::new("A", &["A"], minimal_abc_bytes(), false);
    let mut b = LinkUnit::new("B", &["B"], minimal_abc_bytes(), true);
    a.inherits.push(flex_ids::QName::parse_any("B"));
    b.inherits.push(flex_ids::QName::parse_any("A"));
    let err = link(&[a, b], &LinkConfig::default(), None, &HashSet::new(), None)
        .expect_err("cycle must fail");
    assert!(matches!(err, LinkError::Cycle(_)));
}

#[test]
fn console_link_orders_main_last() {
    let mut a = LinkUnit::new("A", &["A"], vec![1], false);
    a.inherits.push(flex_ids::QName::parse_any("Main"));
    let m = LinkUnit::new("Main", &["Main"], vec![2], true);
    let abcs = link_console(&[a, m]).unwrap();
    assert_eq!(abcs, vec![vec![1], vec![2]]);
}

#[test]
fn framework_scripts_emit_real_abcs_prereq_first() {
    use flex_linker::{FrameworkScript, VERSION_STAMP_DEF, VERSION_STAMP_SOURCE};
    let framework = vec![
        FrameworkScript {
            script_name: "lib/Base".to_string(),
            swc_location: "fw.swc".to_string(),
            linkage: flex_swc::Linkage::Library,
            defs: vec!["lib.Base".to_string()],
            deps: Vec::new(),
            abc: vec![7, 8, 9],
            pres: Vec::new(),
            deps_insertion: Vec::new(),
            library_metadata: Vec::new(),
        },
        FrameworkScript {
            script_name: "lib/App".to_string(),
            swc_location: "fw.swc".to_string(),
            linkage: flex_swc::Linkage::Library,
            defs: vec!["lib.App".to_string()],
            deps: Vec::new(),
            abc: vec![1, 2, 3],
            pres: Vec::new(),
            deps_insertion: Vec::new(),
            library_metadata: Vec::new(),
        },
    ];
    // The version stamp rides along as a unit but must never become a
    // DoABC2 (reference folds it into ProductInfo/Metadata).
    let mut units = vec![LinkUnit::new("Main", &["Main"], minimal_abc_bytes(), true)];
    units[0]
        .references
        .push(flex_ids::QName::parse_any("lib.App"));
    units.push(LinkUnit {
        name: VERSION_STAMP_SOURCE.to_string(),
        definitions: vec![VERSION_STAMP_DEF.to_string()],
        inherits: Vec::new(),
        references: Vec::new(),
        dep_kinds: Vec::new(),
        abc: b"framework_version=4.16.1".to_vec(),
        is_root: false,
        embeds: Vec::new(),
        extra_classes: Vec::new(),
        loader_class: None,
        resource_bundles: Vec::new(),
    });
    let config = LinkConfig {
        metadata_xml: Some("<rdf/>".to_string()),
        script_limits: Some((1000, 60)),
        ..LinkConfig::default()
    };
    let bytes = link_with_framework(
        &units,
        &framework,
        &config,
        None,
        &HashSet::new(),
        None,
        &[],
    )
    .unwrap();
    let buf = swf::decompress_swf(&bytes[..]).unwrap();
    let movie = swf::parse_swf(&buf).unwrap();
    let mut doabcs: Vec<(String, usize)> = Vec::new();
    let mut saw_metadata = false;
    let mut saw_limits = false;
    let mut saw_product_build = false;
    for tag in &movie.tags {
        match tag {
            swf::Tag::DoAbc2(d) => {
                doabcs.push((d.name.to_string_lossy(swf::UTF_8), d.data.len()));
            }
            swf::Tag::Metadata(_) => saw_metadata = true,
            swf::Tag::ScriptLimits { .. } => saw_limits = true,
            swf::Tag::ProductInfo(p) => {
                saw_product_build = p.build_number == 20_171_115;
            }
            _ => {}
        }
    }
    assert!(saw_metadata && saw_limits && saw_product_build);
    // Framework scripts first (prereq order kept), stamp absent.
    assert_eq!(
        doabcs,
        vec![
            ("lib/Base".to_string(), 3),
            ("lib/App".to_string(), 3),
            ("Main".to_string(), minimal_abc_bytes().len()),
        ]
    );
}

#[test]
fn framework_duplicate_def_is_an_error() {
    use flex_linker::FrameworkScript;
    let framework = vec![FrameworkScript {
        script_name: "lib/App".to_string(),
        swc_location: "fw.swc".to_string(),
        linkage: flex_swc::Linkage::Library,
        defs: vec!["lib.App".to_string()],
        deps: Vec::new(),
        abc: vec![1, 2, 3],
        pres: Vec::new(),
        deps_insertion: Vec::new(),
        library_metadata: Vec::new(),
    }];
    // Unit redefining a linked framework def (dot-fold) must fail like
    // Java's `MultipleDefinitionsException`.
    let units = vec![LinkUnit::new(
        "Main",
        &["lib.App"],
        minimal_abc_bytes(),
        true,
    )];
    let err = link_with_framework(
        &units,
        &framework,
        &LinkConfig::default(),
        None,
        &HashSet::new(),
        None,
        &[],
    )
    .expect_err("duplicate def must fail");
    assert!(matches!(err, LinkError::DuplicateSymbol(_)));
}

#[test]
fn symbol_class_folds_colon() {
    assert_eq!(
        format_symbol_class_name("mx.controls:Button"),
        "mx.controls.Button"
    );
    assert_eq!(
        format_symbol_class_name("mx:controls:Button"),
        "mx.controls.Button"
    );
}

#[test]
fn asset_hints_come_from_flex_media() {
    assert_eq!(
        flex_linker::link::asset_tag_hint("image/jpeg"),
        Some("DefineBitsJPEG2")
    );
    assert_eq!(
        flex_linker::link::asset_tag_hint("audio/mpeg"),
        Some("DefineSound")
    );
    assert_eq!(flex_linker::link::asset_tag_hint("nope/nope"), None);
}
