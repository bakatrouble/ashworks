//! Store-provider tests (FLEX-332): the open-document store
//! serves the shared `SourceProvider` seam by compiler path, so
//! the navigation resolver (`nav::build`) runs purely over
//! in-memory buffers — never the disk copies.

use flex_lsp::documents::{Document, DocumentStore, StoreProvider};
use flex_source::SourceProvider;
use std::io::ErrorKind;

fn store() -> DocumentStore {
    let mut store = DocumentStore::new();
    store.insert(
        "file:///w/Main.as".to_string(),
        Document::new(
            "file:///w/Main.as".to_string(),
            "actionscript3".to_string(),
            Some(1),
            "package { public class Main {} }".to_string(),
        ),
    );
    store.insert(
        "file:///w/Util.as".to_string(),
        Document::new(
            "file:///w/Util.as".to_string(),
            "actionscript3".to_string(),
            Some(1),
            "package { public class Util {} }".to_string(),
        ),
    );
    store
}

#[test]
fn store_provider_loads_open_text_by_path() {
    let store = store();
    let provider = StoreProvider::new(&store);
    assert!(provider.is_file("/w/Main.as"));
    assert!(provider.is_file("/w/Util.as"));
    assert_eq!(
        provider.load("/w/Main.as").unwrap(),
        "package { public class Main {} }"
    );
    // URI is the store key, not the compiler path.
    assert!(!provider.is_file("file:///w/Main.as"));
    assert_eq!(
        provider.load("file:///w/Main.as").unwrap_err().kind(),
        ErrorKind::NotFound
    );
    assert_eq!(
        provider.load("/w/Missing.as").unwrap_err().kind(),
        ErrorKind::NotFound
    );
}

#[test]
fn store_provider_sees_unsaved_edits() {
    let mut store = store();
    let provider = StoreProvider::new(&store);
    assert!(provider.load("/w/Util.as").unwrap().contains("Util"));
    // Simulate a didChange replacing the buffer text.
    if let Some(doc) = store.get_mut("file:///w/Util.as") {
        doc.text = "package { public class Renamed {} }".to_string();
    }
    let provider = StoreProvider::new(&store);
    assert_eq!(
        provider.load("/w/Util.as").unwrap(),
        "package { public class Renamed {} }"
    );
}
