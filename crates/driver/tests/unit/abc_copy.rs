//! SWC passthrough adapter ABC copy: the payload is copied verbatim
//! into the compilation unit, and the adapter supports exactly the
//! ABC MIME type. Verbatim byte equality here is the feature
//! contract (passthrough), not reference-output pinning.

use std::path::PathBuf;

use flex_driver::SwcAdapter;
use flex_resolve::{CompilationUnit, Source, SubCompiler, SymbolTable, mime};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("flex_core_abccopy_{}_{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// File-backed copy: source bytes land in `unit.bytes` unchanged.
/// Exact bytes retained — verbatim passthrough is the contract.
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
    assert_eq!(unit.generated.bytes(), Some(payload.as_slice()));
    std::fs::remove_dir_all(&dir).ok();
}

/// In-memory copy lands the same way, and `generate` passes the
/// captured bytes through unchanged (passthrough contract, exact
/// bytes retained).
#[test]
fn inline_abc_copies_and_generate_passes_through() {
    let source = Source::inline("probe.abc", mime::ABC, "abc-bytes");
    let adapter = SwcAdapter::new();
    let mut unit = CompilationUnit::for_source(&source);
    let mut symbols = SymbolTable::default();
    adapter
        .parse1(&source, &mut unit, &mut symbols)
        .expect("parse1");
    assert_eq!(unit.generated.bytes(), Some(b"abc-bytes".as_slice()));
    adapter
        .generate(&source, &mut unit, &mut symbols)
        .expect("generate");
    assert_eq!(unit.generated.bytes(), Some(b"abc-bytes".as_slice()));
    adapter
        .postprocess(&source, &mut unit)
        .expect("postprocess");
    // Negative: an empty payload is copied as empty (Some), which
    // stays distinct from a unit parse1 never touched (None).
    let empty = Source::inline("empty.abc", mime::ABC, "");
    let mut fresh = CompilationUnit::for_source(&empty);
    assert!(fresh.generated.bytes().is_none());
    adapter
        .parse1(&empty, &mut fresh, &mut symbols)
        .expect("parse1 empty");
    assert_eq!(fresh.generated.bytes(), Some(Vec::<u8>::new().as_slice()));
}

/// The adapter accepts only the ABC MIME type; every other type is
/// refused, and it occupies the ABC compiler slot.
#[test]
fn abc_adapter_supports_only_abc_mime() {
    let adapter = SwcAdapter::new();
    assert!(adapter.is_supported(mime::ABC));
    assert!(!adapter.is_supported("text/plain"));
    assert!(!adapter.is_supported(mime::AS));
    assert!(!adapter.is_supported(""));
    assert_eq!(adapter.slot(), flex_resolve::CompilerSlot::Abc);
}
