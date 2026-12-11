//! `flex-oem` crate identifier.

use flex_oem::stub;

#[test]
fn stub_returns_crate_name() {
    assert_eq!(stub(), "flex-oem");
}
