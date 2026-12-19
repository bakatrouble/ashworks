//! `flex debug` parity (FLEX-308 slice 5): modern
//! invocations against direct `flex_fdb::repl::Repl` runs
//! wired the way the legacy adapter wires them (banner,
//! synthetic run lines, keyboard lines) on identical input
//! scripts; stdout and exit codes must match. The legacy
//! adapter itself is pinned by its own suite in
//! `flex-sdk-cli`; the cross-adapter matrix lives there.
//!
//! Both sides queue `.fdbinit` lines the same way (the
//! oracle replicates the adapter's queueing), so a
//! developer-local `.fdbinit` affects both equally.

use super::exit_n;

fn run_modern(args: &[&str], lines: &[&str]) -> (u32, String, String) {
    let owned: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let mut input = lines
        .iter()
        .map(|s| (*s).to_string())
        .collect::<Vec<_>>()
        .into_iter();
    let mut out = String::new();
    let mut err = String::new();
    let code = flex_cli::flex::run_with_stdin(&owned, &mut input, &mut out, &mut err);
    (exit_n(code), out, err)
}

/// Legacy wiring oracle: banner, queued `.fdbinit` + synthetic
/// run lines, then the keyboard script through the REPL.
fn run_legacy(run_lines: &[&str], lines: &[&str]) -> (u32, String, String) {
    use std::io::BufRead as _;
    let mut out = String::new();
    out.push_str(flex_fdb::help::BANNER);
    let cwd = std::env::current_dir().unwrap_or_default();
    let state = flex_fdb::state::CliState::new(cwd.to_string_lossy().into_owned());
    let mut session = flex_fdb::repl::Repl::new(state, &mut out);
    let read_lines = |path: &std::path::Path| -> Option<Vec<String>> {
        let file = std::fs::File::open(path).ok()?;
        Some(
            std::io::BufReader::new(file)
                .lines()
                .map_while(Result::ok)
                .collect(),
        )
    };
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let mut queued: Vec<String> = Vec::new();
    if let Some(home) = &home
        && let Some(init) = read_lines(&home.join(".fdbinit"))
    {
        queued.extend(init);
    }
    if cwd != home.clone().unwrap_or_default()
        && let Some(init) = read_lines(&cwd.join(".fdbinit"))
    {
        queued.extend(init);
    }
    queued.extend(run_lines.iter().map(|s| (*s).to_string()));
    let mut input = lines
        .iter()
        .map(|s| (*s).to_string())
        .collect::<Vec<_>>()
        .into_iter();
    session.run_lines(queued.into_iter(), &mut input);
    (0, out, String::new())
}

#[test]
fn debug_eof_banner_and_prompt_matches_legacy() {
    let (code_m, out_m, err_m) = run_modern(&["debug"], &[]);
    let (code_l, out_l, err_l) = run_legacy(&[], &[]);
    assert_eq!(code_m, code_l);
    assert_eq!(out_m, out_l);
    assert_eq!(err_m, err_l);
    assert!(out_m.starts_with(flex_fdb::help::BANNER));
    assert!(out_m.contains("(fdb) "));
}

#[test]
fn debug_keyboard_script_matches_legacy() {
    let script = ["help", "boguscommand", "quit"];
    let (code_m, out_m, err_m) = run_modern(&["debug"], &script);
    let (code_l, out_l, err_l) = run_legacy(&[], &script);
    assert_eq!(code_m, code_l);
    assert_eq!(out_m, out_l, "modern vs legacy REPL transcript");
    assert_eq!(err_m, err_l);
    assert!(
        out_m.contains("Unknown command 'boguscommand'"),
        "stdout: {out_m}"
    );
}

#[test]
fn debug_uri_positional_matches_legacy_run_line() {
    // Offline launch is gated in the library: the banner
    // lines print and the loop continues to the prompt/EOF.
    let (code_m, out_m, err_m) = run_modern(&["debug", "app.swf"], &[]);
    let (code_l, out_l, err_l) = run_legacy(&["run app.swf"], &[]);
    assert_eq!(code_m, code_l);
    assert_eq!(out_m, out_l);
    assert_eq!(err_m, err_l);
    assert!(
        out_m.contains("Attempting to launch and connect to Player using URL\napp.swf"),
        "stdout: {out_m}"
    );
}

#[test]
fn debug_help_and_translate() {
    let (code, out, err) = run_modern(&["debug", "--help"], &[]);
    assert_eq!(code, 0, "stderr: {err}");
    assert!(out.contains("Usage: flex debug"), "stdout: {out}");
    for flag in [
        "--unit",
        "--fullname",
        "--cd",
        "--port",
        "--ide",
        "--lang",
        "--ws",
        "--ws-port",
        "--ws-token",
    ] {
        assert!(out.contains(flag), "help missing {flag}: {out}");
    }
    assert!(flex_cli::flex::translate(&["debug".to_string()]).is_err());
    assert!(flex_cli::flex::translate(&["debug".to_string(), "--ws".to_string()]).is_err());
    // Unknown options are clap errors on the modern surface
    // (the legacy adapter warns and continues; see tool_debug
    // docs for the listed divergence).
    let (code, _out, _err) = run_modern(&["debug", "--bogus"], &[]);
    assert_eq!(code, 2);
}
