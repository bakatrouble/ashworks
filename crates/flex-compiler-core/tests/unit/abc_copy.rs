//! `AbcCompiler.copyBytecodes` equivalent (`AbcCompiler.java:597-622`)
//! through the port's SWC passthrough adapter: a non-empty ABC
//! payload is copied verbatim into the compilation unit, and the
//! adapter supports exactly the ABC MIME type
//! (`AbcCompiler.java:60-64,81-88`).

use std::path::PathBuf;

use flex_compiler_core::{CompilationUnit, Source, SubCompiler, SwcAdapter, SymbolTable, mime};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("flex_core_abccopy_{}_{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// `copyBytecodes` copies the source bytes into `unit.bytes`
/// unchanged when non-empty (`AbcCompiler.java:606-615`); the
/// file-backed arm reads the `LocalFile` payload
/// (`FileUtils.toByteArray(source.getInputStream())`, `:603-605`).
#[test]
fn parse1_copies_file_backed_abc_bytes_verbatim() {
    let dir = scratch("file");
    let file = dir.join("input.abc");
    let payload: Vec<u8> = (0u8..=255).collect();
    std::fs::write(&file, &payload).unwrap();
    let source = Source::file(file, mime::ABC);
    let adapter = SwcAdapter::new();
    let mut unit = CompilationUnit::for_source(&source);
    let mut symbols = SymbolTable::default();
    adapter
        .parse1(&source, &mut unit, &mut symbols)
        .expect("parse1 copies bytes");
    assert_eq!(unit.bytes.as_deref(), Some(payload.as_slice()));
    std::fs::remove_dir_all(&dir).ok();
}

/// The in-memory arm (`InMemoryFile` bytes via `source.toByteArray()`,
/// `AbcCompiler.java:600-602`) lands in the unit the same way, and
/// `generate` is a passthrough: bytes captured at `parse1` are the
/// emitted bytes (`AbcCompiler.java` emits the loaded ABC).
#[test]
fn inline_abc_copies_and_generate_passes_through() {
    let source = Source::inline("probe.abc", mime::ABC, "abc-bytes");
    let adapter = SwcAdapter::new();
    let mut unit = CompilationUnit::for_source(&source);
    let mut symbols = SymbolTable::default();
    adapter
        .parse1(&source, &mut unit, &mut symbols)
        .expect("parse1");
    assert_eq!(unit.bytes.as_deref(), Some(b"abc-bytes".as_slice()));
    adapter
        .generate(&source, &mut unit, &mut symbols)
        .expect("generate");
    assert_eq!(unit.bytes.as_deref(), Some(b"abc-bytes".as_slice()));
    adapter
        .postprocess(&source, &mut unit)
        .expect("postprocess");
}

/// `AbcCompiler.isSupported` accepts only `MimeMappings.ABC`
/// (`AbcCompiler.java:81-84`: `mimeTypes[0].equals(mimeType)` with
/// the single-element table at `:64`); every other type is refused,
/// and the adapter occupies the ABC compiler slot.
#[test]
fn abc_adapter_supports_only_abc_mime() {
    let adapter = SwcAdapter::new();
    assert!(adapter.is_supported(mime::ABC));
    assert!(!adapter.is_supported("text/plain"));
    assert!(!adapter.is_supported(mime::AS));
    assert!(!adapter.is_supported(""));
    assert_eq!(adapter.slot(), flex_compiler_core::CompilerSlot::Abc);
}
