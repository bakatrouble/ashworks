//! Crate-identity test (moved from `crates/abc/src/lib.rs`).

#[test]
fn stub_returns_crate_name() {
    assert_eq!(abc::stub(), "abc");
}
