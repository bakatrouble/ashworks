//! DigestTool export pieces: recorded collection orders, DOS
//! time conversion, ordered catalog parse + `CatalogWriter`
//! render.

use flex_swc::write::dostime::{dos_to_epoch_millis, epoch_millis_to_dos, repro_epoch_millis};
use flex_swc::{
    Digest, ExportArchive, ExportError, OrderedCatalog, parse_catalog_ordered, persist_export,
    render_export_catalog, set_library_digest,
};

const MINI: &str = include_str!("export_fixture.xml");

#[test]
fn writer_files_keep_recorded_order_first_occurrence_wins() {
    // ZIP: recorded CEN order; a duplicate name keeps its first
    // position (and first DOS stamp lookup), count stays the
    // unfiltered entry count.
    let mut dos_times = std::collections::HashMap::new();
    dos_times.insert("b.txt".to_string(), 0x5822_4205);
    let zip = ExportArchive::Zip {
        order: vec![
            "b.txt".to_string(),
            "a.txt".to_string(),
            "b.txt".to_string(),
            "c.txt".to_string(),
        ],
        dos_times,
        entries: std::collections::HashMap::new(),
    };
    let (files, count) = zip.writer_files();
    assert_eq!(count, 4);
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["b.txt", "a.txt", "c.txt"]);
    assert_eq!(files[0].1, dos_to_epoch_millis(0x5822_4205));
    assert_eq!(files[1].1, dos_to_epoch_millis(0));
    // Exploded: recorded walk order; mod follows last-put wins.
    let exploded = ExportArchive::Exploded {
        root: std::path::PathBuf::new(),
        files: vec![
            ("x.txt".to_string(), 10),
            ("y.txt".to_string(), 20),
            ("x.txt".to_string(), 30),
        ],
    };
    let (files, count) = exploded.writer_files();
    assert_eq!(count, 3);
    assert_eq!(
        files,
        [("x.txt".to_string(), 30), ("y.txt".to_string(), 20)]
    );
}

#[test]
fn dos_roundtrip_is_zone_consistent() {
    // UTC interpretation (FLEX-8): round-trips identically in any
    // local zone — 2024-01-02 03:04:10 packed, plus DOS_TIME_MIN.
    for dos in [0x5822_4205, 0x0021_0000, 0x2100] {
        let epoch = dos_to_epoch_millis(dos);
        assert_eq!(dos, epoch_millis_to_dos(epoch), "dos {dos:#x}");
    }
    // Pre-1980 stamps collapse to DOS_TIME_MIN (0x2100), and the
    // reproducible epoch (0) converts to the DOS floor stamp.
    assert_eq!(0x2100, epoch_millis_to_dos(0));
    assert_eq!(0x2100, epoch_millis_to_dos(dos_to_epoch_millis(0x2100)));
}

fn render(catalog: &OrderedCatalog) -> String {
    render_export_catalog(catalog, &[], 1).expect("render")
}

#[test]
fn ordered_parse_and_render_matches_catalog_writer() {
    let mut catalog = parse_catalog_ordered(MINI).expect("parse");
    let before = render(&catalog);
    assert!(!before.contains("feature-external-deps"), "{before}");
    // <ext> is tossed on read: no ext lines, no external-deps.
    assert!(!before.contains("<ext>"), "{before}");
    // Defs come out TreeSet-sorted even when the file is not.
    let widget_defs: Vec<&str> = before.lines().filter(|l| l.contains("<def id=")).collect();
    assert_eq!(widget_defs[0], "        <def id=\"alpha.First\" />");
    set_library_digest(
        &mut catalog,
        &Digest {
            digest_type: Digest::SHA_256.to_string(),
            signed: false,
            value: "deadbeef".to_string(),
        },
    );
    let after = render(&catalog);
    // Unsigned slot replaced in place (last value wins, first-seen
    // key order); signed sibling retained second.
    let digest_lines: Vec<&str> = after.lines().filter(|l| l.contains("<digest ")).collect();
    assert_eq!(digest_lines.len(), 2, "{after}");
    assert!(digest_lines[0].contains("value=\"deadbeef\""), "{after}");
    assert!(digest_lines[1].contains("signed=\"true\""), "{after}");
    // Typeless dep renders type="null".
    assert!(
        after.contains("<dep id=\"no.type.dep\" type=\"null\" />"),
        "{after}"
    );
}

/// Byte-shape pins for the re-export writer (FLEX-32 genco
/// respell): the genco form writes the normalized declaration
/// and a single space before `/>` on digest lines; the
/// structure-equivalence test below proves the old Java
/// spellings carried the same catalog. The golden harness
/// hashes the normalized catalog, whose tag-spacing mask
/// equates the two spellings; see `docs/workflow/swc-gencode.md`.
#[test]
fn export_render_spelling_pins() {
    let catalog = parse_catalog_ordered(MINI).expect("parse");
    let text = render(&catalog);
    let mut lines = text.lines();
    assert_eq!(
        lines.next(),
        Some("<?xml version=\"1.0\" encoding=\"utf-8\"?>"),
        "{text}"
    );
    let digest_lines: Vec<&str> = text.lines().filter(|l| l.contains("<digest ")).collect();
    assert!(digest_lines.iter().all(|l| l.ends_with("\" />")), "{text}");
}

/// The pre-respell (Java `CatalogWriter`) bytes of the MINI
/// fixture render, captured from the byte-exact writer and
/// kept as the structure-equivalence oracle (element order
/// updated to recorded order when the hash-bucket walks were
/// deleted: dep type groups, metadata merge, digest slots).
const OLD_EXPORT_BYTES: &str = concat!(
    "<?xml version=\"1.0\" encoding =\"utf-8\"?>\n",
    "<swc xmlns=\"http://www.adobe.com/flash/swccatalog/9\">\n",
    "  <versions>\n",
    "    <swc version=\"1.2\" />\n",
    "    <flex version=\"4.16.1\" build=\"20171115\" minimumSupportedVersion=\"3.0.0\" />\n",
    "  </versions>\n",
    "  <features>\n",
    "    <feature-script-deps />\n",
    "    <feature-components />\n",
    "    <feature-files />\n",
    "  </features>\n",
    "  <components>\n",
    "    <component className=\"com.example.Widget\" name=\"Widget\" uri=\"http://example.com/widgets\" icon=\"icons/widget.png\" docs=\"docs/widget.html\" preview=\"preview/widget.png\"  />\n",
    "    <component className=\"com.example.Gadget\"  />\n",
    "  </components>\n",
    "  <libraries>\n",
    "    <library path=\"library.swf\">\n",
    "      <script name=\"com/example/Widget\" mod=\"1700000000000\" signatureChecksum=\"12345\" >\n",
    "        <def id=\"alpha.First\" /> \n",
    "        <def id=\"com.example.Widget\" /> \n",
    "        <def id=\"zeta.Last\" /> \n",
    "        <dep id=\"no.type.dep\" type=\"null\" /> \n",
    "        <dep id=\"flash.display.Sprite\" type=\"i\" /> \n",
    "        <dep id=\"com.example.Gadget\" type=\"s\" /> \n",
    "      </script>\n",
    "      <script name=\"com/example/Gadget\" mod=\"1700000001000\" >\n",
    "        <def id=\"com.example.Gadget\" /> \n",
    "      </script>\n",
    "      <keep-as3-metadata>\n",
    "        <metadata name=\"Zeta\" />\n",
    "        <metadata name=\"alpha\" />\n",
    "        <metadata name=\"Managed\" />\n",
    "        <metadata name=\"Bindable\" />\n",
    "        <metadata name=\"second-block\" />\n",
    "      </keep-as3-metadata>\n",
    "      <digests>\n",
    "        <digest type=\"SHA-256\" signed=\"false\" value=\"0000oldunsigned\"   />\n",
    "        <digest type=\"SHA-256\" signed=\"true\" value=\"1111oldsigned\"   />\n",
    "      </digests>\n",
    "    </library>\n",
    "  </libraries>\n",
    "  <files>\n",
    "  </files>\n",
    "</swc>\n",
);

/// Respell structure equivalence for the re-export path: the
/// genco form parses to the identical canonical event sequence
/// as the captured Java-spelled bytes (with element order
/// updated from hash-bucket to recorded order; intra-tag
/// spellings and content are unchanged).
#[test]
fn export_respelled_matches_old_bytes_structure() {
    let catalog = parse_catalog_ordered(MINI).expect("parse");
    let text = render(&catalog);
    assert_eq!(
        super::support::catalog_canonical_events(&text),
        super::support::catalog_canonical_events(OLD_EXPORT_BYTES),
        "new:\n{text}\nold:\n{OLD_EXPORT_BYTES}"
    );
}

#[test]
fn duplicate_script_name_fails_render() {
    let dup = MINI.replace("com/example/Gadget", "com/example/Widget");
    let catalog = parse_catalog_ordered(&dup).expect("parse");
    assert_eq!(
        Err("com/example/Widget".to_string()),
        render_export_catalog(&catalog, &[], 1)
    );
}

#[test]
fn strict_unknown_and_feature_errors() {
    let err = parse_catalog_ordered("<swc><bogus/></swc>").unwrap_err();
    assert_eq!(
        "unknown element bogus found in swc section in catalog.xml.",
        err.to_string()
    );
    let feat = MINI.replace(
        "<feature-files />",
        "<feature-files /><feature-bogus required=\"true\" />",
    );
    let err = parse_catalog_ordered(&feat).unwrap_err();
    assert_eq!(
        "an unsupported, required feature within a SWC was found: feature-bogus",
        err.to_string()
    );
    let bad_long = MINI.replace("mod=\"1700000000000\"", "mod=\"abc\"");
    let err = parse_catalog_ordered(&bad_long).unwrap_err();
    assert_eq!("For input string: \"abc\"", err.to_string());
}

#[test]
fn zip_save_failure_is_one_clean_line_naming_the_tmp_path() {
    // The reachable IO fault on the digest path (tmp open under a
    // missing parent) surfaces as one clean diagnostic line: the
    // failing tmp path plus the OS error, no stack frames.
    let location = std::path::Path::new("/nonexistent/jevs1-dir/out.swc");
    let archive = ExportArchive::Zip {
        order: Vec::new(),
        dos_times: std::collections::HashMap::new(),
        entries: std::collections::HashMap::new(),
    };
    let err = persist_export(location, &archive, b"<swc/>", &[]).unwrap_err();
    assert_eq!(
        err,
        ExportError::ZipSaveFailed(
            "error: cannot create output '/nonexistent/jevs1-dir/out.swc.tmp': \
             No such file or directory\n"
                .to_string()
        )
    );
}

#[test]
fn metadata_blocks_merge_in_recorded_order() {
    // Two keep-as3-metadata blocks merge in recorded order;
    // the duplicate `alpha` keeps its first position only.
    let catalog = parse_catalog_ordered(MINI).expect("parse");
    let text = render(&catalog);
    let metas: Vec<&str> = text.lines().filter(|l| l.contains("<metadata ")).collect();
    assert_eq!(
        vec![
            "        <metadata name=\"Zeta\" />",
            "        <metadata name=\"alpha\" />",
            "        <metadata name=\"Managed\" />",
            "        <metadata name=\"Bindable\" />",
            "        <metadata name=\"second-block\" />",
        ],
        metas,
        "{text}"
    );
}

#[test]
fn assemble_archive_is_byte_identical_across_runs() {
    // FLEX-8: library ProductInfo/Metadata stamps and ZIP DOS times
    // derive from the reproducible epoch, never the wall clock.
    let build = || {
        flex_swc::assemble_archive(
            &[flex_swc::CatalogScript {
                name: "com/example/Widget".to_string(),
                modtime: repro_epoch_millis(),
                signature_checksum: Some(7),
                defs: vec!["com.example:Widget".to_string()],
                deps: Vec::new(),
            }],
            &[],
            &[],
            &[],
            &["com/example/Widget".to_string()],
            "com.example.Widget",
            &[],
        )
    };
    assert_eq!(build(), build());
}
