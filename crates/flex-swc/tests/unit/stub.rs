//! `flex-swc` crate identifier.

use flex_swc::stub;

#[test]
fn stub_returns_crate_name() {
    assert_eq!(stub(), "flex-swc");
}
