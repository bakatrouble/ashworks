use flex_mxml::stub;

#[test]
fn stub_returns_crate_name() {
    assert_eq!(stub(), "flex-mxml");
}
