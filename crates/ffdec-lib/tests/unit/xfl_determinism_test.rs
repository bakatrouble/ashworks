// SPDX-License-Identifier: LGPL-3.0-or-later
//! XFL export determinism: the same SWF exported
//! with threads 1 and threads 8 (repeatedly) must
//! produce byte-identical packages, including
//! `DOMDocument.xml` folder order. Regression
//! cover for folder sets that reached the writer
//! in hash-iteration order (component naming
//! returned `HashSet<String>` folders) and for
//! the wall-clock epoch stamp in symbol itemIDs.

use std::collections::{BTreeMap, HashSet};
use std::io::Write as _;

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::xfl::as2_component_converter::As2State;
use ffdec_lib::flash::xfl::component_definition::ComponentDefinition;
use ffdec_lib::flash::xfl::component_library::ComponentLibrary;
use ffdec_lib::flash::xfl::{FlaVersion, XflExportSettings, export_package_with};

fn tag_header(id: u16, len: usize) -> Vec<u8> {
    let code = (id << 6) | u16::try_from(len).unwrap_or(0);
    code.to_le_bytes().to_vec()
}

fn tag(id: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if payload.len() < 63 {
        out.extend(tag_header(id, payload.len()));
    } else {
        out.extend(tag_header(id, 63));
        out.extend(u32::try_from(payload.len()).unwrap_or(0).to_le_bytes());
    }
    out.extend_from_slice(payload);
    out
}

fn swf_with_tags(tags: &[(u16, &[u8])]) -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    for (id, payload) in tags {
        body.extend(tag(*id, payload));
    }
    body.extend(tag(1, &[]));
    body.extend(tag(0, &[]));
    let mut out: Vec<u8> = Vec::new();
    out.extend(b"FWS");
    out.push(10);
    let total = 8 + 2 + 2 + 2 + body.len();
    out.extend(u32::try_from(total).unwrap_or(0).to_le_bytes());
    out.extend([0x08, 0x00]);
    out.extend(0x1800_u16.to_le_bytes());
    out.extend(2_u16.to_le_bytes());
    out.extend(body);
    out
}

fn define_sprite(id: u16, inner: &[(u16, &[u8])]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend(id.to_le_bytes());
    payload.extend(1_u16.to_le_bytes());
    for (tid, data) in inner {
        payload.extend(tag(*tid, data));
    }
    payload.extend(tag(0, &[]));
    payload
}

fn name_class_tag(entries: &[(u16, &str)]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend(u16::try_from(entries.len()).unwrap_or(0).to_le_bytes());
    for (id, name) in entries {
        payload.extend(id.to_le_bytes());
        payload.extend_from_slice(name.as_bytes());
        payload.push(0);
    }
    payload
}

fn name_character(id: u16, name: &str) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend(id.to_le_bytes());
    payload.extend_from_slice(name.as_bytes());
    payload.push(0);
    payload
}

fn place_object2(character_id: u16, depth: u16) -> Vec<u8> {
    let mut payload = vec![0x02];
    payload.extend(depth.to_le_bytes());
    payload.extend(character_id.to_le_bytes());
    payload
}

/// AS3 Button component with its skin sprites
/// (exercises component library naming folders),
/// a named sprite (authored folder path), and a
/// lossless bitmap (media item + payload file).
fn fixture_swf() -> Vec<u8> {
    let button = define_sprite(2, &[(1, &[])]);
    let skin_a = define_sprite(3, &[(1, &[])]);
    let skin_b = define_sprite(4, &[(1, &[])]);
    let named = define_sprite(5, &[(1, &[])]);
    // DefineBitsLossless: 32-bit ARGB 1x1, one
    // zlib-compressed pixel row.
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder
        .write_all(&[255, 0x11, 0x22, 0x33])
        .expect("zlib row written");
    let zlib = encoder.finish().expect("zlib stream finishes");
    let mut bitmap: Vec<u8> = vec![7, 0, 5, 1, 0, 1, 0];
    bitmap.extend(zlib);
    let classes = name_class_tag(&[
        (2, "fl.controls.Button"),
        (3, "BackButtonNormal"),
        (4, "BackButtonOver"),
    ]);
    let named_a = name_character(5, "Zeta/Inner/Thing");
    let placed_button = place_object2(2, 1);
    let placed_named = place_object2(5, 2);
    let placed_bitmap = place_object2(7, 3);
    swf_with_tags(&[
        (69, &[0x08, 0x00, 0x00, 0x00]),
        (39, &button),
        (39, &skin_a),
        (39, &skin_b),
        (39, &named),
        (20, &bitmap),
        (76, &classes),
        (40, &named_a),
        (26, &placed_button),
        (26, &placed_named),
        (26, &placed_bitmap),
    ])
}

fn read_tree(dir: &std::path::Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &std::path::Path, dir: &std::path::Path, out: &mut BTreeMap<String, Vec<u8>>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .expect("output dir readable")
            .filter_map(Result::ok)
            .collect();
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let rel = path
                    .strip_prefix(root)
                    .expect("entry under root")
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, std::fs::read(&path).expect("output file readable"));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn xfl_export_is_byte_identical_across_thread_counts() {
    let swf = Swf::from_bytes(&fixture_swf()).expect("fixture SWF parses");
    let base = std::env::temp_dir().join(format!("xfl-det-{}", std::process::id()));
    let mut reference: Option<BTreeMap<String, Vec<u8>>> = None;
    for (label, threads) in [
        ("t1", 1_usize),
        ("t8a", 8),
        ("t8b", 8),
        ("t1b", 1),
        ("t8c", 8),
        ("t8d", 8),
    ] {
        let dir = base.join(label);
        let _ = std::fs::remove_dir_all(&dir);
        let settings = XflExportSettings {
            threads,
            ..Default::default()
        };
        export_package_with(&swf, &dir, settings, FlaVersion::Cs6, "det")
            .expect("XFL export succeeds");
        let tree = read_tree(&dir);
        if let Some(expected) = &reference {
            assert_eq!(&tree, expected, "output tree differs for {label}");
        } else {
            // Non-vacuous fixture: folders, a
            // component symbol, media, and the
            // bitmap payload all reach the package.
            let document = String::from_utf8_lossy(
                tree.get("DOMDocument.xml")
                    .expect("DOMDocument.xml present"),
            );
            assert!(
                document.matches("DOMFolderItem").count() >= 2,
                "folder items present: {document}"
            );
            assert!(
                document.contains("<media>"),
                "media section present: {document}"
            );
            let is_xml = |k: &String| {
                std::path::Path::new(k)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
            };
            assert!(
                tree.keys().any(|k| k.starts_with("LIBRARY/") && is_xml(k)),
                "symbol files present: {:?}",
                tree.keys().collect::<Vec<_>>()
            );
            assert!(
                tree.keys().any(|k| k.starts_with("LIBRARY/") && !is_xml(k)),
                "bitmap payload present: {:?}",
                tree.keys().collect::<Vec<_>>()
            );
            reference = Some(tree);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn as3_component_folders_keep_character_order() {
    let swf = Swf::from_bytes(&swf_with_tags(&[
        (69, &[0x08, 0x00, 0x00, 0x00]),
        (39, &define_sprite(2, &[(1, &[])])),
        (39, &define_sprite(3, &[(1, &[])])),
    ]))
    .expect("fixture SWF parses");
    let definition = |name: &str| ComponentDefinition {
        name: name.to_string(),
        ..Default::default()
    };
    let components: BTreeMap<i32, ComponentDefinition> =
        [(2, definition("Zeta/Comp")), (3, definition("Alpha/Comp"))]
            .into_iter()
            .collect();
    let characters: HashSet<i32> = [2, 3].into_iter().collect();
    let classes: HashSet<String> = HashSet::new();
    let library = ComponentLibrary::new();
    // Repeated calls: hash iteration order varies
    // per set instance, so one pass proves little.
    for _ in 0..8 {
        let mut names: BTreeMap<i32, String> = BTreeMap::new();
        let folders =
            library.initialize_names(&swf, &characters, &components, &classes, &mut names);
        let ordered: Vec<&str> = folders.iter().map(String::as_str).collect();
        assert_eq!(
            ordered,
            ["Zeta", "Alpha"],
            "folders keep first-seen character order, not hash order"
        );
    }
}

#[test]
fn as2_component_folders_keep_character_order() {
    let exports = name_class_tag(&[(2, "expB"), (3, "expA")]);
    let swf = Swf::from_bytes(&swf_with_tags(&[
        (69, &[0x00, 0x00, 0x00, 0x00]),
        (39, &define_sprite(2, &[(1, &[])])),
        (39, &define_sprite(3, &[(1, &[])])),
        (56, &exports),
    ]))
    .expect("fixture SWF parses");
    let state = As2State {
        legacy_assets: [2, 3].into_iter().collect(),
        legacy_asset_names: [
            ("expB".to_string(), "Zeta/Item".to_string()),
            ("expA".to_string(), "Alpha/Item".to_string()),
        ]
        .into_iter()
        .collect(),
        ..Default::default()
    };
    for _ in 0..8 {
        let mut names: BTreeMap<i32, String> = BTreeMap::new();
        let folders = state.initialize_names(&swf, &mut names);
        let ordered: Vec<&str> = folders.iter().map(String::as_str).collect();
        assert_eq!(
            ordered,
            ["Zeta", "Alpha"],
            "folders keep first-seen character order, not hash order"
        );
    }
}
