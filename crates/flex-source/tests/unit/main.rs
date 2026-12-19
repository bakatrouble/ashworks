//! Unit tests for `flex-source` (public API only; out of `src/`
//! per the layout rules).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_source::{FileSystemSourceProvider, InMemorySourceProvider, SourceProvider};
use std::io::ErrorKind;

#[test]
fn in_memory_load_is_file_and_missing() {
    let provider = InMemorySourceProvider::new()
        .with_source("Main.as", "package { public class Main {} }")
        .with_source("Util.as", "package { public class Util {} }");
    assert!(provider.is_file("Main.as"));
    assert!(provider.is_file("Util.as"));
    assert!(!provider.is_file("Nope.as"));
    assert_eq!(
        provider.load("Util.as").unwrap(),
        "package { public class Util {} }"
    );
    let err = provider.load("Nope.as").unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);
}

#[test]
fn in_memory_insert_replaces_and_reports_previous() {
    let mut provider = InMemorySourceProvider::new();
    assert_eq!(provider.insert("A.as", "one"), None);
    assert_eq!(provider.insert("A.as", "two"), Some("one".to_string()));
    assert_eq!(provider.load("A.as").unwrap(), "two");
}

#[test]
fn in_memory_from_iterator() {
    let provider: InMemorySourceProvider = [
        ("A.as".to_string(), "a".to_string()),
        ("B.as".to_string(), "b".to_string()),
    ]
    .into_iter()
    .collect();
    assert!(provider.is_file("A.as"));
    assert_eq!(provider.load("B.as").unwrap(), "b");
}

#[test]
fn forwarding_impls_and_dyn_dispatch() {
    let provider = InMemorySourceProvider::new().with_source("A.as", "a");
    // `&P` forwarding.
    let by_ref = &provider;
    assert_eq!(by_ref.load("A.as").unwrap(), "a");
    assert!(by_ref.is_file("A.as"));
    // `Box<P>` forwarding and trait-object dispatch.
    let boxed: Box<dyn SourceProvider> = Box::new(provider);
    assert_eq!(boxed.load("A.as").unwrap(), "a");
    assert!(!boxed.is_file("B.as"));
}

#[test]
fn filesystem_provider_roots_in_order() {
    let base = std::env::temp_dir().join(format!("flex-source-test-{}-roots", std::process::id()));
    let first = base.join("first");
    let second = base.join("second");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    std::fs::write(second.join("Only.as"), "second").unwrap();
    std::fs::write(first.join("Both.as"), "first").unwrap();
    std::fs::write(second.join("Both.as"), "second").unwrap();

    let provider = FileSystemSourceProvider::with_roots(vec![first.clone(), second.clone()]);
    assert!(provider.is_file("Only.as"));
    assert_eq!(provider.load("Only.as").unwrap(), "second");
    // First root wins when both name the file.
    assert_eq!(provider.load("Both.as").unwrap(), "first");
    assert!(!provider.is_file("Nope.as"));
    let err = provider.load("Nope.as").unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn filesystem_single_root_constructor() {
    let base = std::env::temp_dir().join(format!("flex-source-test-{}-single", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("A.as"), "a").unwrap();
    let provider = FileSystemSourceProvider::with_root(base.clone());
    assert_eq!(provider.load("A.as").unwrap(), "a");
    let _ = std::fs::remove_dir_all(&base);
}
