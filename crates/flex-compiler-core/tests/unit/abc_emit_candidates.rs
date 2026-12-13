//! `order_player_versions`: the configured target player's
//! `playerglobal.swc` is the first chain source; the rest follow in
//! descending version-directory order.

use std::path::PathBuf;

use flex_compiler_core::abc_emit::order_player_versions;

fn player(version: &str) -> PathBuf {
    PathBuf::from(format!("/sdk/libs/player/{version}/playerglobal.swc"))
}

#[test]
fn configured_target_sorts_first() {
    let mut paths = vec![player("10.2"), player("27.0"), player("11.0")];
    order_player_versions(&mut paths, Some("11.0"));
    assert_eq!(paths[0], player("11.0"));
}

#[test]
fn remaining_versions_descend_without_a_target() {
    let mut paths = vec![player("10.2"), player("27.0"), player("11.0")];
    order_player_versions(&mut paths, None);
    assert_eq!(paths, vec![player("27.0"), player("11.0"), player("10.2")]);
}

#[test]
fn unknown_target_falls_back_to_descending_order() {
    let mut paths = vec![player("10.2"), player("27.0")];
    order_player_versions(&mut paths, Some("99.9"));
    assert_eq!(paths, vec![player("27.0"), player("10.2")]);
}
