//! `flex-swf` crate identifier.

use flex_swf::stub;

#[test]
fn stub_returns_crate_name() {
    assert_eq!(stub(), "flex-swf");
}
