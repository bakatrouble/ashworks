//! `Source` identity and text loading (`Source.java`): backing-file
//! size, constructor flags for the SourceList/SourcePath family, and
//! the ASC `InputBuffer` decoding `decode_source_text` applies
//! (UTF-8 lossy, UTF-16 by BOM mark).

use std::path::PathBuf;

use flex_compiler_core::{Source, decode_source_text, mime};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("flex_core_srcid_{}_{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// Java `Source.size()` is `file.size()` (`Source.java:380-383`):
/// bytes of the backing file, or the inline text length for
/// in-memory sources. Sources with no backing bytes report zero.
#[test]
fn source_size_matches_backing_bytes() {
    let dir = scratch("size");
    let file = dir.join("Probe.as");
    std::fs::write(&file, "12345").unwrap();
    assert_eq!(Source::file(file.clone(), mime::AS).size(), 5);
    // Inline text: byte length, not char count.
    assert_eq!(Source::inline("Probe.as", mime::AS, "héllo").size(), 6);
    // No backing bytes at all (synthetic unit): zero.
    assert_eq!(Source::new("ghost.as", mime::AS, "inline", 0).size(), 0);
    std::fs::remove_dir_all(&dir).ok();
}

/// The SourceList/SourcePath constructor family hardcodes
/// `isDebuggable=true` (`Source.java:64-76`: the `(file, pathRoot,
/// …)` and FileSpec ctors pass `true`); the port's plain `new`
/// carries the same default, and `root` marks the root flag with
/// the `SourceList` owner tag.
#[test]
fn source_plain_ctor_defaults_debuggable_true() {
    let plain = Source::new("App.mxml", mime::MXML, "SourceList", 7);
    assert!(plain.is_debuggable);
    assert!(!plain.is_internal);
    assert!(!plain.is_root);
    assert_eq!(plain.fingerprint, 7);

    let root = Source::root("App.mxml", mime::MXML);
    assert!(root.is_root);
    assert_eq!(root.owner, "SourceList");

    let on_disk = Source::file("com/example/Foo.as", mime::AS);
    assert_eq!(on_disk.owner, "SourcePath");
    assert_eq!(on_disk.name, "com/example/Foo.as");
    assert_eq!(
        on_disk.file_path.as_deref(),
        Some(std::path::Path::new("com/example/Foo.as"))
    );
}

/// `Source.loadText` resolves inline text first, then the backing
/// file (`Source.java` `getText` chain; the inline arm is the port's
/// generated-unit carrier).
#[test]
fn load_text_prefers_inline_then_file() {
    let dir = scratch("load");
    let file = dir.join("Probe.as");
    std::fs::write(&file, "package p { public class Probe {} }").unwrap();
    let from_file = Source::file(file, mime::AS);
    assert_eq!(
        from_file.load_text().expect("file text"),
        "package p { public class Probe {} }"
    );
    let mut both = from_file.clone();
    both.inline_text = Some("inline wins".into());
    assert_eq!(both.load_text().expect("inline text"), "inline wins");
    std::fs::remove_dir_all(&dir).ok();
}

/// ASC `InputBuffer.createBuffer` decoding: plain bytes decode as
/// UTF-8 lossily, and a UTF-16 BOM (either mark) decodes as UTF-16
/// in the marked endianness (see `source.rs`: the reference's
/// skip-three/always-BE garbling is deliberately fixed).
#[test]
fn decode_source_text_utf8_lossy_and_utf16_bom() {
    assert_eq!(decode_source_text(b"package p {}"), "package p {}");
    assert_eq!(decode_source_text(b"a\xffb"), "a\u{fffd}b");
    assert_eq!(decode_source_text(b""), "");

    let mut le = vec![0xff, 0xfe];
    for unit in "hello".encode_utf16() {
        le.extend_from_slice(&unit.to_le_bytes());
    }
    assert_eq!(decode_source_text(&le), "hello");

    let mut be = vec![0xfe, 0xff];
    for unit in "hello".encode_utf16() {
        be.extend_from_slice(&unit.to_be_bytes());
    }
    assert_eq!(decode_source_text(&be), "hello");

    // BOM only decodes to empty; an odd trailing byte is one
    // replacement char (negative: it must not silently drop or
    // shift the preceding units).
    assert_eq!(decode_source_text(&[0xff, 0xfe]), "");
    assert_eq!(decode_source_text(&[0xfe, 0xff]), "");
    let mut odd = le.clone();
    odd.push(0x00);
    assert_eq!(decode_source_text(&odd), "hello\u{fffd}");
    // The old garbled form is gone: LE bytes must not read as BE.
    assert_ne!(decode_source_text(&le), "ello\u{fffd}");
}
