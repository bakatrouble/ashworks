//! `order_player_versions`: the configured target player's
//! `playerglobal.swc` is the first chain source; the rest follow in
//! descending version-directory order.

use std::path::PathBuf;

use flex_compiler_core::abc_emit::order_player_versions;

fn player(version: &str) -> PathBuf {
    PathBuf::from(format!("/sdk/libs/player/{version}/playerglobal.swc"))
}

#[test]
fn player_version_ordering_with_and_without_target() {
    let run = |target: Option<&str>| {
        let mut paths = vec![player("10.2"), player("27.0"), player("11.0")];
        order_player_versions(&mut paths, target);
        paths
    };
    // With a configured target, that player sorts first.
    assert_eq!(run(Some("11.0"))[0], player("11.0"));
    // Without a target, all remaining versions descend.
    assert_eq!(
        run(None),
        vec![player("27.0"), player("11.0"), player("10.2")]
    );
}

#[test]
fn unknown_target_falls_back_to_descending_order() {
    let mut paths = vec![player("10.2"), player("27.0")];
    order_player_versions(&mut paths, Some("99.9"));
    assert_eq!(paths, vec![player("27.0"), player("10.2")]);
}
