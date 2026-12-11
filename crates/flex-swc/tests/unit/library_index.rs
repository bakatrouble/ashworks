//! `library.swf` index: DoABC2/script join, SymbolClass, frame labels.

use flex_swc::{LibraryIndexError, LibrarySwfIndex};

use super::support::fixture_index;

#[test]
fn joins_abc_and_symbol_class() {
    let index = fixture_index();
    assert_eq!(index.swf_version, 10);
    assert_eq!(
        index.abc_for_script("mx/controls/Button"),
        Some([0x10, 0x00, 0x2e, 0x00].as_slice())
    );
    assert_eq!(index.abc_for_script("nope"), None);
    // Colon-insensitive symbol lookup, like SwcLibrary.getSymbol.
    assert_eq!(index.symbol_id("mx.controls.Button"), Some(1));
    assert_eq!(index.symbol_id("mx.controls:Button"), Some(1));
    assert_eq!(index.labels, vec!["Frame1"]);
    assert_eq!(index.symbol_def_names(), vec!["mx.controls:Button"]);
}

#[test]
fn bad_bytes_are_an_error() {
    assert!(matches!(
        LibrarySwfIndex::parse(b"not a swf at all"),
        Err(LibraryIndexError::Swf(_))
    ));
}
