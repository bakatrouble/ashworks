use flex_sdk_cli::fdb::state::CliState;

/// Drive the REPL directly over scripted lines.
fn drive(lines: &[&str]) -> (String, CliState) {
    let mut out = String::new();
    let state = CliState::new("/tmp".to_string());
    let mut repl = flex_sdk_cli::fdb::repl::Repl::new(state, &mut out);
    let mut keyboard = lines
        .iter()
        .map(|line| (*line).to_string())
        .collect::<Vec<_>>()
        .into_iter();
    let queued = std::iter::empty::<String>();
    repl.run_lines(queued, &mut keyboard);
    let state = repl.into_state();
    (out, state)
}

#[test]
fn quit_stops_and_prompts_before_each_line() {
    let (out, _) = drive(&["pwd", "quit", "pwd"]);
    assert_eq!(out.matches("(fdb) ").count(), 2);
    assert!(out.contains("/tmp"));
}

#[test]
fn unknown_command_message() {
    let (out, _) = drive(&["zebra", "quit"]);
    assert!(out.contains("Unknown command 'zebra', ignoring it"));
}

#[test]
fn ambiguous_command_lists_candidates() {
    let (out, _) = drive(&["st", "quit"]);
    assert!(out.contains("Ambiguous command 'st':"), "{out}");
    assert!(out.contains("stepi"), "{out}");
}

#[test]
fn comment_and_blank_lines_ignored() {
    let (out, _) = drive(&["# a comment", "", "quit"]);
    assert!(!out.contains("Unknown command"), "{out}");
}

#[test]
fn help_command_and_topic() {
    let (out, _) = drive(&["help break", "quit"]);
    assert!(out.contains("Set breakpoint at specified line or function."));
    let (out, _) = drive(&["help inf fil", "quit"]);
    assert!(out.contains("Display names and numbers of the files"));
    let (out, _) = drive(&["help zebra", "quit"]);
    assert!(out.contains("Undefined command."));
}

#[test]
fn tutorial_command() {
    let (out, _) = drive(&["tutorial", "quit"]);
    assert!(out.contains("A typical fdb session:"));
}

#[test]
fn set_convenience_variable_and_show_properties() {
    let (out, state) = drive(&["set $listsize = 25", "show properties", "quit"]);
    assert_eq!(
        state.properties.get("$listsize").map(String::as_str),
        Some("25")
    );
    assert!(out.contains("$listsize = 25"), "{out}");
}

#[test]
fn set_without_expression_and_without_operator() {
    let (out, _) = drive(&["set", "quit"]);
    assert!(out.contains("Set command requires a variable followed by an expression"));
    let (out, _) = drive(&["set x 3", "quit"]);
    assert!(
        out.contains("Expression must contain '=' operator."),
        "{out}"
    );
}

#[test]
fn directory_add_show_and_reset() {
    let (out, state) = drive(&["directory /src:/lib", "show directories", "quit"]);
    assert_eq!(
        state.source_directories,
        vec!["/src".to_string(), "/lib".to_string()]
    );
    assert!(out.contains("Source directories searched:"));
    assert!(out.contains("  /src"));
    let (_, state) = drive(&["directory /src", "directory", "quit"]);
    assert_eq!(state.source_directories, vec!["/tmp".to_string()]);
}

#[test]
fn session_commands_report_no_session_offline() {
    for line in [
        "continue", "step", "next", "finish", "print x", "list", "break 12",
    ] {
        let (out, _) = drive(&[line, "quit"]);
        assert!(
            out.contains("Command not valid without a session."),
            "{line}: {out}"
        );
    }
}

#[test]
fn empty_line_repeats_step_command() {
    let (out, _) = drive(&["step", "", "quit"]);
    assert_eq!(
        out.matches("Command not valid without a session.").count(),
        2,
        "{out}"
    );
}

#[test]
fn display_undisplay_info_display() {
    let (out, state) = drive(&["display emp.name", "display x", "info display", "quit"]);
    assert_eq!(state.displays.len(), 2);
    assert!(out.contains("emp.name"), "{out}");
    let (_, state) = drive(&["display emp.name", "undisplay 1", "quit"]);
    assert!(state.displays.is_empty());
    let (out, _) = drive(&["info display", "quit"]);
    assert!(out.contains("No display expressions."), "{out}");
}

#[test]
fn info_and_show_without_subcommand_print_help() {
    let (out, _) = drive(&["info", "quit"]);
    assert!(out.contains("List of info subcommands:"));
    let (out, _) = drive(&["show", "quit"]);
    assert!(out.contains("List of show subcommands:"));
}

#[test]
fn abbreviations_dispatch() {
    let (out, _) = drive(&["h bre", "q"]);
    assert!(
        out.contains("Set breakpoint at specified line or function."),
        "{out}"
    );
}

#[test]
fn run_with_uri_prints_launch_banner_and_named_gate() {
    // No Flash Player launcher exists in this build (GATE-LIVE-PLAYER):
    // the reference banner prints, then the explicit gate line.
    let (out, _) = drive(&["run http://example.invalid/app.mxml", "quit"]);
    assert!(
        out.contains("Attempting to launch and connect to Player using URL"),
        "{out}"
    );
    assert!(out.contains("http://example.invalid/app.mxml"), "{out}");
    assert!(
        out.contains("Launching a player process is not supported by this build."),
        "{out}"
    );
}

#[test]
fn source_missing_file_and_missing_path() {
    let (out, _) = drive(&["source", "quit"]);
    assert!(
        out.contains("'source' command requires pathname of file to source."),
        "{out}"
    );
    let (out, _) = drive(&["source /nonexistent-fdb-roots.txt", "quit"]);
    assert!(
        out.contains("/nonexistent-fdb-roots.txt: No such file or directory."),
        "{out}"
    );
}

#[test]
fn source_file_lines_execute_without_prompts() {
    let dir = std::env::temp_dir().join(format!("fdb-repl-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let path = dir.join("cmds.txt");
    std::fs::write(&path, "pwd\n").expect("write cmds");
    let line = format!("source {}", path.display());
    let (out, _) = drive(&[&line, "quit"]);
    let _ = std::fs::remove_file(&path);
    assert!(out.contains("/tmp"), "{out}");
    // Only the outer keyboard reads prompt.
    assert_eq!(out.matches("(fdb) ").count(), 2, "{out}");
}
