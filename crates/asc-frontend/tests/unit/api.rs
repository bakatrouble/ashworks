//! Crate-surface smoke test (was `lib.rs` unit test).

use asc_frontend::stub;

#[test]
fn stub_returns_crate_name() {
    assert_eq!(stub(), "asc-frontend");
}
