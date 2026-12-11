//! Unit tests for `flex_media::stub` (public API only).
use flex_media::stub;
#[test]
fn stub_returns_crate_name() {
    assert_eq!(stub(), "flex-media");
}
