//! Adapter-level tests: `processArgs` argv grammar and the
//! banner/`(fdb)`-prompt EOF path of
//! [`ashworks_compat::fdb::run`].

use std::process::ExitCode;

#[test]
fn parse_args_covers_process_args_spellings() {
    let args: Vec<String> = [
        "-unit",
        "-f",
        "-ide",
        "-cd",
        "/some/where",
        "-p",
        "7936",
        "-lang",
        "en_US",
        "movie.swf",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    let mut err = String::new();
    let startup = ashworks_compat::fdb::parse_fdb_argv(&args, &mut err);
    assert!(err.is_empty(), "stderr: {err}");
    assert!(startup.unit);
    assert!(startup.fullname);
    assert!(startup.ide);
    assert_eq!(startup.cd_path.as_deref(), Some("/some/where"));
    assert_eq!(startup.connect_port, Some(7936));
    assert_eq!(startup.lang.as_deref(), Some("en_US"));
    assert_eq!(startup.run_lines, ["run movie.swf"]);
}

#[test]
fn parse_args_reports_unknown_option_verbatim() {
    let mut err = String::new();
    let startup = ashworks_compat::fdb::parse_fdb_argv(&["-bogus".to_string()], &mut err);
    assert_eq!(err, "Unknown command-line argument: -bogus\n");
    assert_eq!(startup.run_lines, Vec::<String>::new());
}

#[test]
fn run_at_eof_prints_banner_and_prompt_only() {
    // No .fdbinit is checked in beside this crate, and the
    // assertions tolerate a developer-local one (banner prefix,
    // prompt presence) rather than mutating the process env.
    let mut input = Vec::<String>::new().into_iter();
    let mut out = String::new();
    let mut err = String::new();
    let code = ashworks_compat::fdb::run(&[], &mut input, &mut out, &mut err);
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(err.is_empty(), "stderr: {err}");
    assert!(
        out.starts_with(ash_fdb::help::BANNER),
        "stdout should start with the banner, got: {out}"
    );
    assert!(out.contains("(fdb) "), "stdout should prompt: {out}");
}
