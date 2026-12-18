use flex_sdk_cli::fdb::commands::{COMMANDS, INFO_COMMANDS, Match, SHOW_COMMANDS, determine};

#[test]
fn exact_and_unique_prefix_resolve() {
    assert_eq!(determine(COMMANDS, "break"), Match::Hit(1));
    assert_eq!(determine(COMMANDS, "bre"), Match::Hit(1));
    assert_eq!(determine(COMMANDS, "quit"), Match::Hit(32));
}

#[test]
fn single_character_takes_first_table_hit() {
    // 'b' hits break before bt in g_commandArray order.
    assert_eq!(determine(COMMANDS, "b"), Match::Hit(1));
    // 's' hits step before stepi/set/show/source.
    let hit = determine(COMMANDS, "s");
    assert!(matches!(hit, Match::Hit(i) if COMMANDS[i] == "step"));
    // 'c' hits continue before catch/cf/clear/commands/condition/connect.
    let hit = determine(COMMANDS, "c");
    assert!(matches!(hit, Match::Hit(i) if COMMANDS[i] == "continue"));
}

#[test]
fn ambiguous_prefix_lists_candidates() {
    let hit = determine(COMMANDS, "st");
    match hit {
        Match::Ambiguous(names) => {
            assert_eq!(names, vec!["step".to_string(), "stepi".to_string()]);
        }
        other => panic!("expected Ambiguous, got {other:?}"),
    }
    let hit = determine(COMMANDS, "cle");
    assert!(matches!(hit, Match::Hit(i) if COMMANDS[i] == "clear"));
}

#[test]
fn unknown_and_empty() {
    assert_eq!(determine(COMMANDS, "zebra"), Match::Unknown);
    assert_eq!(determine(COMMANDS, ""), Match::Unknown);
}

#[test]
fn exact_first_hit_wins_over_longer_candidates() {
    // "step" is an exact first hit among step/stepi.
    assert!(matches!(determine(COMMANDS, "step"), Match::Hit(i) if COMMANDS[i] == "step"));
    assert!(matches!(determine(COMMANDS, "next"), Match::Hit(i) if COMMANDS[i] == "next"));
}

#[test]
fn info_and_show_subtables() {
    assert!(
        matches!(determine(INFO_COMMANDS, "fil"), Match::Hit(i) if INFO_COMMANDS[i] == "files")
    );
    assert!(matches!(determine(INFO_COMMANDS, "s"), Match::Hit(i) if INFO_COMMANDS[i] == "stack"));
    assert!(matches!(determine(SHOW_COMMANDS, "n"), Match::Hit(i) if SHOW_COMMANDS[i] == "net"));
    assert!(
        matches!(determine(SHOW_COMMANDS, "mem"), Match::Hit(i) if SHOW_COMMANDS[i] == "memory")
    );
}

#[test]
fn canonical_aliases() {
    assert_eq!(flex_sdk_cli::fdb::commands::canonical("nexti"), "next");
    assert_eq!(flex_sdk_cli::fdb::commands::canonical("stepi"), "step");
    assert_eq!(flex_sdk_cli::fdb::commands::canonical("bt"), "info stack");
    assert_eq!(
        flex_sdk_cli::fdb::commands::canonical("where"),
        "info stack"
    );
    assert_eq!(flex_sdk_cli::fdb::commands::canonical("break"), "break");
}
