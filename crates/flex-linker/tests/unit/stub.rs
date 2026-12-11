//! [`flex_linker::stub`] smoke test.
use flex_linker::stub;

#[test]
fn stub_returns_crate_name() {
    assert_eq!(stub(), "flex-linker");
}
