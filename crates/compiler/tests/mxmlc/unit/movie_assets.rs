//! `movie` asset-staging tests: the wanted binary/cursor class rules,
//! driven through the public [`flex_compiler::mxmlc::movie::link::link_movie`] with
//! synthetic asset SWCs so the same wanted-class sets are asserted on the
//! emitted tags.

use std::collections::HashSet;

use flex_compiler::mxmlc::movie::link::{MovieLinkInputs, link_movie};
use flex_compiler::mxmlc::staging::FrameEntry;

pub(crate) const MASK_SHADER_CLASS: &str =
    "mx.graphics.shaderClasses.LuminosityMaskShader_ShaderClass";

pub(crate) fn swf_tag(id: u16, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if body.len() < 63 {
        let len = u16::try_from(body.len()).expect("tiny fixture tag");
        out.extend_from_slice(&((id << 6 | len).to_le_bytes()));
    } else {
        out.extend_from_slice(&((id << 6 | 0x3F).to_le_bytes()));
        let len = u32::try_from(body.len()).expect("tiny fixture tag");
        out.extend_from_slice(&len.to_le_bytes());
    }
    out.extend_from_slice(body);
    out
}

/// Minimal uncompressed SWF carrying exactly `tags` (empty RECT, 1 fps).
pub(crate) fn tiny_swf(tags: &[Vec<u8>]) -> Vec<u8> {
    let mut body = vec![0x00]; // empty RECT (Nbits = 0)
    body.extend_from_slice(&0x0100u16.to_le_bytes()); // 1.0 fps
    body.extend_from_slice(&1u16.to_le_bytes()); // 1 frame
    for tag in tags {
        body.extend_from_slice(tag);
    }
    body.extend_from_slice(&[0, 0]); // End
    let len = 8 + body.len();
    let mut out = b"FWS".to_vec();
    out.push(9);
    let len = u32::try_from(len).expect("tiny fixture swf");
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&body);
    out
}

pub(crate) fn symbol_class_tag(links: &[(u16, &str)]) -> Vec<u8> {
    let count = u16::try_from(links.len()).expect("tiny fixture");
    let mut body = count.to_le_bytes().to_vec();
    for (id, name) in links {
        body.extend_from_slice(&id.to_le_bytes());
        body.extend_from_slice(name.as_bytes());
        body.push(0);
    }
    swf_tag(76, &body)
}

pub(crate) fn define_binary_tag(id: u16, data: &[u8]) -> Vec<u8> {
    let mut body = id.to_le_bytes().to_vec();
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(data);
    swf_tag(87, &body)
}

/// One `.swc` whose `library.swf` binds each `(id, class)` to `payload`
/// through its own `SymbolClass` (the `SwcLibrary` asset flow).
pub(crate) fn write_asset_swc(dir: &std::path::Path, name: &str, binaries: &[(u16, &str, &[u8])]) {
    use std::io::Write as _;
    let mut tags = Vec::new();
    let mut links = Vec::new();
    for (id, class, payload) in binaries {
        tags.push(define_binary_tag(*id, payload));
        links.push((*id, *class));
    }
    tags.push(symbol_class_tag(&links));
    let swf = tiny_swf(&tags);
    let file = std::fs::File::create(dir.join("libs").join(name)).expect("create swc");
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("library.swf", opts)
        .expect("zip library.swf");
    zip.write_all(&swf).expect("write library.swf");
    zip.finish().expect("finish swc");
}

pub(crate) fn linked_set(defs: &[&str]) -> HashSet<String> {
    let mut set = HashSet::new();
    for def in defs {
        set.insert(def.to_string());
        set.insert(def.replace(':', "."));
        set.insert(def.replace('.', ":"));
    }
    set
}

/// Frame-2 `ExportAssets` names across the emitted movie, in emission
/// order (reference export order: the staged asset order).
pub(crate) fn export_assets(bytes: &[u8]) -> Vec<String> {
    let buf = swf::decompress_swf(bytes).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let mut out = Vec::new();
    for tag in &movie.tags {
        if let swf::Tag::ExportAssets(exports) = tag {
            for export in exports {
                out.push(export.name.to_string_lossy(swf::UTF_8));
            }
        }
    }
    out
}

/// One framework script whose SWC carries the given binary assets.
pub(crate) fn framework_with(
    dir: &std::path::Path,
    swc: &str,
    defs: &[&str],
) -> flex_linker::FrameworkScript {
    flex_linker::FrameworkScript {
        script_name: "assets".to_string(),
        swc_location: dir.join("libs").join(swc).to_string_lossy().into_owned(),
        linkage: flex_swc::Linkage::Library,
        defs: defs.iter().map(ToString::to_string).collect(),
        deps: Vec::new(),
        abc: flex_linker::minimal_abc_bytes(),
        pres: Vec::new(),
        deps_insertion: Vec::new(),
        library_metadata: Vec::new(),
    }
}

pub(crate) fn asset_flexlib(binaries: &[(u16, &str, &[u8])]) -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-movie-asset-{}-{n}", std::process::id()));
    std::fs::create_dir_all(dir.join("libs")).expect("create libs");
    write_asset_swc(&dir, "assets.swc", binaries);
    dir
}

/// Same inputs as the layout tests but with linked framework scripts.
pub(crate) fn link_inputs_with<'a>(
    units: &'a [flex_linker::LinkUnit],
    bootstrap: &'a flex_linker::FlexBootstrap,
    framework: &'a [flex_linker::FrameworkScript],
    reachable: &'a HashSet<String>,
) -> MovieLinkInputs<'a> {
    static EMPTY_EXTERNS: std::sync::LazyLock<HashSet<String>> =
        std::sync::LazyLock::new(HashSet::new);
    static EMPTY_FRAMES: &[FrameEntry] = &[];
    static EMPTY_RSLS: &[flex_linker::RslLink] = &[];
    MovieLinkInputs {
        units,
        framework,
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
        optimizer: None,
        jobs: 1,
        reachable,
        rsl_links: EMPTY_RSLS,
        keep_metadata: Vec::new(),
        registration_records: &[],
        defs_tags: Vec::new(),
    }
}

/// Names of `units`, for tests where every compiled unit links.
pub(crate) fn reachable_of(units: &[flex_linker::LinkUnit]) -> HashSet<String> {
    units.iter().map(|unit| unit.name.clone()).collect()
}

#[test]
fn wanted_binaries_follow_the_linked_closure() {
    let dir = asset_flexlib(&[
        (
            1,
            "mx.graphics.shaderClasses.LuminosityShader_ShaderClass",
            b"lum",
        ),
        (
            2,
            "mx.graphics.shaderClasses.LuminosityMaskShader_ShaderClass",
            b"mask",
        ),
        (3, "mx.graphics.shaderClasses.HueShader_ShaderClass", b"hue"),
    ]);
    // spark-button shape: all 3 shader classes linked → all 3 staged.
    let linked = linked_set(&[
        "mx.graphics.shaderClasses:LuminosityShader_ShaderClass",
        "mx.graphics.shaderClasses:LuminosityMaskShader_ShaderClass",
        "mx.graphics.shaderClasses:HueShader_ShaderClass",
    ]);
    let single = flex_linker::FlexBootstrap::single_frame("ButtonTests");
    let units = vec![flex_linker::LinkUnit::new(
        "ButtonTests",
        &["ButtonTests"],
        flex_linker::minimal_abc_bytes(),
        true,
    )];
    let framework = vec![framework_with(
        &dir,
        "assets.swc",
        &linked.iter().map(String::as_str).collect::<Vec<_>>(),
    )];
    let bytes = link_movie(link_inputs_with(
        &units,
        &single,
        &framework,
        &reachable_of(&units),
    ))
    .expect("link");
    assert_eq!(
        export_assets(&bytes),
        vec![
            "mx.graphics.shaderClasses.LuminosityShader_ShaderClass".to_string(),
            "mx.graphics.shaderClasses.HueShader_ShaderClass".to_string(),
            "mx.graphics.shaderClasses.LuminosityMaskShader_ShaderClass".to_string(),
        ]
    );
    // halo-button shape: no mask linked, single frame → no mask staged.
    let linked = linked_set(&["mx.graphics.shaderClasses:LuminosityShader_ShaderClass"]);
    let framework = vec![framework_with(
        &dir,
        "assets.swc",
        &linked.iter().map(String::as_str).collect::<Vec<_>>(),
    )];
    let bytes = link_movie(link_inputs_with(
        &units,
        &single,
        &framework,
        &reachable_of(&units),
    ))
    .expect("link");
    assert_eq!(
        export_assets(&bytes),
        vec!["mx.graphics.shaderClasses.LuminosityShader_ShaderClass".to_string()]
    );
    // Empty closure (css targets before the style closure lands) → none.
    let empty: &[flex_linker::FrameworkScript] = &[];
    let bytes = link_movie(link_inputs_with(
        &units,
        &single,
        empty,
        &reachable_of(&units),
    ))
    .expect("link");
    assert!(export_assets(&bytes).is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn mask_binary_follows_linked_closure_not_loader_class() {
    let dir = asset_flexlib(&[
        (
            1,
            "mx.graphics.shaderClasses.LuminosityShader_ShaderClass",
            b"lum",
        ),
        (
            2,
            "mx.graphics.shaderClasses.LuminosityMaskShader_ShaderClass",
            b"mask",
        ),
    ]);
    let sysmanager =
        flex_linker::FlexBootstrap::preloaded("Test", "_Test_mx_managers_SystemManager");
    let factory = flex_linker::FlexBootstrap::preloaded(
        "spark_cobalt",
        "spark_cobalt_mx_core_FlexModuleFactory",
    );
    let units = vec![flex_linker::LinkUnit::new(
        "Test",
        &["Test"],
        flex_linker::minimal_abc_bytes(),
        true,
    )];

    // General rule: the mask binary is staged iff its class is in the
    // linked closure, regardless of loader class. Java exports the assets
    // of linked units only (SimpleMovie.java:258-284), and the mask is
    // reached through MaskUtil/GroupBase (MaskUtil.as:161-162,
    // GroupBase.as:1282) — never through the bootstrap loader.
    let with_mask = linked_set(&[
        "mx.graphics.shaderClasses:LuminosityShader_ShaderClass",
        "mx.graphics.shaderClasses:LuminosityMaskShader_ShaderClass",
    ]);
    let defs: Vec<&str> = with_mask.iter().map(String::as_str).collect();
    let framework = vec![framework_with(&dir, "assets.swc", &defs)];
    for bootstrap in [&sysmanager, &factory] {
        let bytes = link_movie(link_inputs_with(
            &units,
            bootstrap,
            &framework,
            &reachable_of(&units),
        ))
        .expect("link");
        assert!(
            export_assets(&bytes).contains(&MASK_SHADER_CLASS.to_string()),
            "linked mask staged for {:?}: {:?}",
            bootstrap.loader_class,
            export_assets(&bytes)
        );
    }

    // Mask not linked: a SystemManager loader plus a sibling theme shader
    // must NOT conjure it (the removed corpus-keyed heuristic).
    let without_mask = linked_set(&["mx.graphics.shaderClasses:LuminosityShader_ShaderClass"]);
    let defs: Vec<&str> = without_mask.iter().map(String::as_str).collect();
    let framework = vec![framework_with(&dir, "assets.swc", &defs)];
    let bytes = link_movie(link_inputs_with(
        &units,
        &sysmanager,
        &framework,
        &reachable_of(&units),
    ))
    .expect("link");
    assert!(
        !export_assets(&bytes).contains(&MASK_SHADER_CLASS.to_string()),
        "unlinked mask not staged: {:?}",
        export_assets(&bytes)
    );

    // Empty closure → no mask even with the loader (never invent).
    let empty: &[flex_linker::FrameworkScript] = &[];
    let bare = link_movie(link_inputs_with(
        &units,
        &sysmanager,
        empty,
        &reachable_of(&units),
    ))
    .expect("link");
    assert!(export_assets(&bare).is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

/// DoABC2 names in emission order.
fn doabc_names(bytes: &[u8]) -> Vec<String> {
    let buf = swf::decompress_swf(bytes).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let mut out = Vec::new();
    for tag in &movie.tags {
        if let swf::Tag::DoAbc2(abc) = tag {
            out.push(abc.name.to_string_lossy(swf::UTF_8));
        }
    }
    out
}

/// `-compiler.optimize=false` takes the unmerged per-script branch
/// (reference PostLink merge skipped); debug does the same; the
/// default optimized link keeps the single merged `frame1` blob.
#[test]
fn optimize_false_emits_per_script_units() {
    let units = vec![
        flex_linker::LinkUnit::new("Main", &["Main"], flex_linker::minimal_abc_bytes(), true),
        flex_linker::LinkUnit::new(
            "Helper",
            &["Helper"],
            flex_linker::minimal_abc_bytes(),
            false,
        ),
    ];
    let bootstrap = flex_linker::FlexBootstrap::single_frame("Main");
    let reachable = reachable_of(&units);
    let empty: &[flex_linker::FrameworkScript] = &[];

    let merged = link_movie(link_inputs_with(&units, &bootstrap, empty, &reachable))
        .expect("optimized link");
    assert_eq!(doabc_names(&merged), vec!["frame1".to_string()]);

    let mut no_opt = link_inputs_with(&units, &bootstrap, empty, &reachable);
    no_opt.optimize = false;
    let unmerged = link_movie(no_opt).expect("unoptimized link");
    assert_eq!(
        doabc_names(&unmerged),
        vec!["Main".to_string(), "Helper".to_string()]
    );

    let mut debug_inputs = link_inputs_with(&units, &bootstrap, empty, &reachable);
    debug_inputs.debug = true;
    let debug_out = link_movie(debug_inputs).expect("debug link");
    assert_eq!(
        doabc_names(&debug_out),
        vec!["Main".to_string(), "Helper".to_string()]
    );
}
