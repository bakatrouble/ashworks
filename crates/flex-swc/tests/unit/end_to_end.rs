//! End-to-end spike: ZIP → archive → catalog → cache → group lookup
//! → `library.swf` full Ruffle load.

use std::io::{Cursor, Write as _};

use flex_swc::{CATALOG_XML, LIBRARY_SWF, SwcArchive, SwcCache, SwcGroup};

use super::support::{SAMPLE, fixture_swf_bytes};

#[test]
fn end_to_end_fixture_swc() {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default();
        writer.start_file(CATALOG_XML, opts).unwrap();
        writer.write_all(SAMPLE.as_bytes()).unwrap();
        writer.start_file(LIBRARY_SWF, opts).unwrap();
        // Real minimal SWF (v10, zlib), encoded by Ruffle `swf`.
        writer
            .write_all(&fixture_swf_bytes(10, swf::Compression::Zlib))
            .unwrap();
        writer.finish().unwrap();
    }
    let bytes = buf.into_inner();

    // Archive layer.
    let archive =
        SwcArchive::from_reader(Cursor::new(bytes.clone()), "spike.swc".to_string()).unwrap();
    let catalog = archive.parse_catalog().unwrap();
    assert_eq!(catalog.script_count(), 1);
    assert_eq!(catalog.def_count(), 1);
    let mem = archive.verify_library_swf(LIBRARY_SWF).unwrap();
    assert_eq!(mem.version, 10);
    assert!(mem.is_compressed());

    // Cache + group layers (via a temp file so mtime logic runs).
    let dir = std::env::temp_dir().join("flex_swc_spike");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("spike.swc");
    std::fs::write(&path, &bytes).unwrap();
    let mut cache = SwcCache::new();
    let locs = cache.load_path(&path).unwrap();
    assert_eq!(locs.len(), 1);
    let group = SwcGroup::from_cache(&cache, &locs);
    assert_eq!(group.swc_count(), 1);
    let owner = group.lookup_def("mx.controls:Button").unwrap();
    assert_eq!(owner.script_name, "mx/controls/Button");
    std::fs::remove_file(&path).ok();
}
