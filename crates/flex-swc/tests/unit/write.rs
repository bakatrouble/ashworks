//! SWC write path: catalog bytes, `library.swf` tags and archive layout.

use std::io::Read as _;

use flex_swc::write::{
    CatalogComponent, CatalogFile, CatalogInput, CatalogScript, assemble_archive, library_swf,
    render,
};

fn sample_script() -> CatalogScript {
    CatalogScript {
        name: "a/B".into(),
        modtime: 7,
        signature_checksum: Some(9),
        defs: vec!["a:B".into()],
        deps: vec![("Object".into(), "i".into())],
    }
}

#[test]
fn catalog_bytes_match_catalog_writer() {
    let scripts = [sample_script()];
    let text = render(&CatalogInput {
        scripts: &scripts,
        components: &[],
        files: &[],
        metadata: &[],
        digest: "aa",
    });
    let mut expected = String::new();
    expected.push_str("<?xml version=\"1.0\" encoding =\"utf-8\"?>\n");
    expected.push_str("<swc xmlns=\"http://www.adobe.com/flash/swccatalog/9\">\n");
    expected.push_str("  <versions>\n");
    expected.push_str("    <swc version=\"1.2\" />\n");
    expected.push_str(
        "    <flex version=\"4.16.1\" build=\"20171115\" minimumSupportedVersion=\"3.0.0\" />\n",
    );
    expected.push_str("  </versions>\n");
    expected.push_str("  <features>\n");
    expected.push_str("    <feature-script-deps />\n");
    expected.push_str("    <feature-files />\n");
    expected.push_str("  </features>\n");
    expected.push_str("  <libraries>\n");
    expected.push_str("    <library path=\"library.swf\">\n");
    expected.push_str("      <script name=\"a/B\" mod=\"7\" signatureChecksum=\"9\" >\n");
    expected.push_str("        <def id=\"a:B\" /> \n");
    expected.push_str("        <dep id=\"Object\" type=\"i\" /> \n");
    expected.push_str("      </script>\n");
    expected.push_str("      <digests>\n");
    expected.push_str("        <digest type=\"SHA-256\" signed=\"false\" value=\"aa\"   />\n");
    expected.push_str("      </digests>\n");
    expected.push_str("    </library>\n");
    expected.push_str("  </libraries>\n");
    expected.push_str("  <files>\n");
    expected.push_str("  </files>\n");
    expected.push_str("</swc>\n");
    assert_eq!(text, expected);
}

#[test]
fn components_and_files_render_in_schema_order() {
    let text = render(&CatalogInput {
        scripts: &[],
        components: &[CatalogComponent {
            class_name: "com.acme:NsApi".into(),
            name: Some("NsApi".into()),
            uri: Some("http://acme.example.com/ns".into()),
        }],
        files: &[CatalogFile {
            path: "GREETING".into(),
            modtime: 3,
        }],
        metadata: &["Bindable".into()],
        digest: "bb",
    });
    let feature = text.find("<feature-components />").expect("feature");
    let files = text.find("<file path=\"GREETING\"").expect("file");
    assert!(feature < files);
    assert!(text.contains("    <component className=\"com.acme:NsApi\" name=\"NsApi\" uri=\"http://acme.example.com/ns\"  />\n"));
    assert!(text.contains("      <keep-as3-metadata>\n        <metadata name=\"Bindable\" />\n"));
}

#[test]
fn library_swf_has_one_doabc2_per_script_and_symbol_class() {
    let names = ["a/B".to_string(), "a/C".to_string()];
    let bytes = library_swf(&names, "root_Class", &flex_swc::write::minimal_abc());
    let buf = swf::decompress_swf(bytes.as_slice()).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("valid SWF");
    assert_eq!(movie.header.num_frames(), 1);
    let mut abc_names = Vec::new();
    let mut symbols = 0;
    for tag in &movie.tags {
        match tag {
            swf::Tag::DoAbc2(abc) => {
                abc_names.push(abc.name.to_string_lossy(swf::UTF_8));
            }
            swf::Tag::SymbolClass(links) => {
                symbols += links.len();
                assert_eq!(links[0].id, 0);
                assert_eq!(
                    links[0].class_name.to_string_lossy(swf::UTF_8),
                    "root_Class"
                );
            }
            _ => {}
        }
    }
    assert_eq!(abc_names, ["a/B", "a/C"]);
    assert_eq!(symbols, 1);
}

#[test]
fn library_swf_debug_movie_uses_best_speed_zlib() {
    // Java `TagEncoder.getCompressionLevel` (`TagEncoder.java:173-175`):
    // a movie with a `DebugEncoder` (`isDebug()`, `:168-171`, created by
    // the `debugID` handler `:254-262` when a `DebugID` tag is written)
    // deflates at `Deflater.BEST_SPEED` (`SwfEncoder.java:126-127`,
    // zlib header `78 01`). `library_swf_with_payloads` always emits
    // `EnableDebugger2` + `DebugId`, so the stream is BestSpeed.
    let names = ["a/B".to_string()];
    let bytes = library_swf(&names, "root_Class", &flex_swc::write::minimal_abc());
    assert_eq!(bytes.get(..3), Some(&b"CWS"[..]));
    assert_eq!(bytes.get(8..10), Some(&[0x78, 0x01][..]));
}

#[test]
fn archive_holds_catalog_and_library_with_matching_digest() {
    let scripts = [sample_script()];
    let bytes = assemble_archive(
        &scripts,
        &[],
        &[],
        &[],
        &["a/B".to_string()],
        "root_Class",
        &[("GREETING".to_string(), b"hi".to_vec())],
    );
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("zip");
    let mut names: Vec<String> = (0..zip.len())
        .map(|i| {
            zip.by_index(i)
                .expect("entry")
                .name()
                .expect("name")
                .to_string()
        })
        .collect();
    names.sort();
    assert_eq!(names, ["GREETING", "catalog.xml", "library.swf"]);
    let mut catalog = String::new();
    zip.by_name("catalog.xml")
        .expect("catalog")
        .read_to_string(&mut catalog)
        .expect("read");
    let mut swf = Vec::new();
    zip.by_name("library.swf")
        .expect("swf")
        .read_to_end(&mut swf)
        .expect("read");
    let parsed = flex_swc::parse_catalog_xml(&catalog).expect("catalog parses");
    let library = parsed.libraries.values().next().expect("library");
    assert_eq!(library.digests[0].value, flex_swc::compute_sha256_hex(&swf));
}
