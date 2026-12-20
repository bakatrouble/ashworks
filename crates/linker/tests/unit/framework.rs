//! Framework closure tests.
use flex_linker::framework::{is_version_stamp, movie_keep_metadata, resolve_framework_closure};
use flex_swc::{Linkage, SwcCache, SwcContext};
use std::collections::HashSet;
use std::io::Write;

/// Build one synthetic SWC: catalog with typed deps + a `library.swf`
/// carrying one named `DoABC2` per script (encoded by Ruffle `swf`,
/// never hand-rolled).
fn write_swc(
    dir: &std::path::Path,
    name: &str,
    catalog: &str,
    scripts: &[(&str, &[u8])],
) -> std::path::PathBuf {
    let header = swf::Header {
        compression: swf::Compression::None,
        version: 10,
        stage_size: swf::Rectangle {
            x_min: swf::Twips::ZERO,
            x_max: swf::Twips::from_pixels(550.0),
            y_min: swf::Twips::from_pixels(400.0),
            y_max: swf::Twips::from_pixels(400.0),
        },
        frame_rate: swf::Fixed8::from_f32(24.0),
        num_frames: 1,
    };
    let mut tags: Vec<swf::Tag<'_>> = Vec::new();
    for (script, abc) in scripts {
        tags.push(swf::Tag::DoAbc2(swf::DoAbc2 {
            flags: swf::DoAbc2Flag::empty(),
            name: swf::SwfStr::from_bytes(script.as_bytes()),
            data: abc,
        }));
    }
    tags.push(swf::Tag::ShowFrame);
    let mut swf_bytes = Vec::new();
    swf::write_swf(&header, &tags, &mut swf_bytes).unwrap();

    let path = dir.join(name);
    let file = std::fs::File::create(&path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("catalog.xml", opts).unwrap();
    zip.write_all(catalog.as_bytes()).unwrap();
    zip.start_file("library.swf", opts).unwrap();
    zip.write_all(&swf_bytes).unwrap();
    zip.finish().unwrap();
    path
}

fn fixture_ctx() -> (SwcCache, SwcContext) {
    let dir = std::env::temp_dir().join(format!("flex_linker_fw_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // App → Lib (prereq i) → Base (prereq i); Lib also has a plain
    // expression dep on Util; Player is external-linkage.
    let catalog = r#"<swc><versions><swc version="1.2"/></versions>
      <libraries><library path="library.swf">
        <script name="lib/App" mod="3"><def id="lib.App"/><dep id="lib.Lib" type="i"/></script>
        <script name="lib/Lib" mod="2"><def id="lib.Lib"/><dep id="lib.Base" type="i"/><dep id="lib.Util" type="e"/></script>
        <script name="lib/Base" mod="1"><def id="lib.Base"/></script>
        <script name="lib/Util" mod="1"><def id="lib.Util"/></script>
        <script name="play/Player" mod="1"><def id="flash.display.Sprite"/></script>
      </library></libraries></swc>"#;
    let path = write_swc(
        &dir,
        "fw.swc",
        catalog,
        &[
            ("lib/App", &[1]),
            ("lib/Lib", &[2]),
            ("lib/Base", &[3]),
            ("lib/Util", &[4]),
            ("play/Player", &[5]),
        ],
    );
    let mut cache = SwcCache::new();
    cache.max_entries = None;
    let loc = cache.load(&path).unwrap();
    let ctx = SwcContext::build(&cache, &[(loc.clone(), Linkage::Library)]);
    (cache, ctx)
}

#[test]
fn closure_orders_prereqs_first_with_real_abcs() {
    let (cache, ctx) = fixture_ctx();
    let local = HashSet::new();
    let closure = resolve_framework_closure(
        &["lib.App".to_string()],
        &local,
        &ctx,
        &cache,
        false,
        &[],
        &HashSet::new(),
    )
    .unwrap();
    let names: Vec<&str> = closure
        .scripts
        .iter()
        .map(|s| s.script_name.as_str())
        .collect();
    // Prerequisites before dependants (post-order DFS): Base, Lib, then
    // App; Util joins via Lib's plain expression edge only after its
    // script is visited — the same order Java's `DependencyWalker`
    // produces (the `di` drain runs at visit time, the queue after the
    // whole stack unwinds).
    assert_eq!(names, vec!["lib/Base", "lib/Lib", "lib/App", "lib/Util"]);
    assert_eq!(closure.scripts[0].abc, vec![3]);
    assert!(closure.extern_refs.is_empty());
    assert!(closure.unresolved.is_empty());
}

#[test]
fn extern_linkage_is_referenced_never_linked() {
    let dir = std::env::temp_dir().join(format!("flex_linker_fw_ext_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let lib_catalog = r#"<swc><versions><swc version="1.2"/></versions>
      <libraries><library path="library.swf">
        <script name="lib/Widget" mod="1"><def id="lib.Widget"/><dep id="flash.display.Sprite" type="i"/></script>
      </library></libraries></swc>"#;
    let ext_catalog = r#"<swc><versions><swc version="1.2"/></versions>
      <libraries><library path="library.swf">
        <script name="play/Player" mod="1"><def id="flash.display.Sprite"/></script>
      </library></libraries></swc>"#;
    let lib = write_swc(&dir, "lib.swc", lib_catalog, &[("lib/Widget", &[9])]);
    let ext = write_swc(&dir, "ext.swc", ext_catalog, &[("play/Player", &[7])]);
    let mut cache = SwcCache::new();
    cache.max_entries = None;
    let lib_loc = cache.load(&lib).unwrap();
    let ext_loc = cache.load(&ext).unwrap();
    let ctx = SwcContext::build(
        &cache,
        &[(lib_loc, Linkage::Library), (ext_loc, Linkage::External)],
    );
    let closure = resolve_framework_closure(
        &["lib.Widget".to_string()],
        &HashSet::new(),
        &ctx,
        &cache,
        false,
        &[],
        &HashSet::new(),
    )
    .unwrap();
    assert_eq!(closure.scripts.len(), 1);
    assert_eq!(closure.scripts[0].script_name, "lib/Widget");
    assert_eq!(
        closure.extern_refs,
        vec!["flash.display.Sprite".to_string()]
    );
    assert!(closure.unresolved.is_empty());
}

#[test]
fn closure_carries_library_keep_metadata() {
    // `SwcLibrary.getMetadata` feeds the FlexMovie PostLink keep set:
    // each closure script carries its owning library's catalog list.
    let dir = std::env::temp_dir().join(format!("flex_linker_fw_meta_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let catalog = r#"<swc><versions><swc version="1.2"/></versions>
      <libraries><library path="library.swf">
        <keep-as3-metadata><metadata name="Bindable"/><metadata name="Custom"/></keep-as3-metadata>
        <script name="lib/Widget" mod="1"><def id="lib.Widget"/></script>
      </library></libraries></swc>"#;
    let path = write_swc(&dir, "lib.swc", catalog, &[("lib/Widget", &[9])]);
    let mut cache = SwcCache::new();
    cache.max_entries = None;
    let loc = cache.load(&path).unwrap();
    let ctx = SwcContext::build(&cache, &[(loc, Linkage::Library)]);
    let closure = resolve_framework_closure(
        &["lib.Widget".to_string()],
        &HashSet::new(),
        &ctx,
        &cache,
        false,
        &[],
        &HashSet::new(),
    )
    .unwrap();
    assert_eq!(closure.scripts.len(), 1);
    assert_eq!(
        closure.scripts[0].library_metadata,
        vec!["Bindable", "Custom"]
    );
    // Keep set = user names ∪ linked libraries' lists.
    let user = ["Embed".to_string()];
    let keep = movie_keep_metadata(&user, &closure.scripts);
    assert_eq!(
        keep,
        HashSet::from(["Bindable", "Custom", "Embed"].map(str::to_string))
    );
    // No linked scripts: user names only (never the defaults).
    assert_eq!(
        movie_keep_metadata(&user, &[]),
        HashSet::from(["Embed".to_string()])
    );
}

#[test]
fn version_stamp_detection() {
    assert!(is_version_stamp(
        "_framework_version",
        &["_FrameworkVersion".to_string()]
    ));
    assert!(is_version_stamp(
        "other",
        &["_FrameworkVersion".to_string()]
    ));
    assert!(!is_version_stamp("Main", &["Main".to_string()]));
}
