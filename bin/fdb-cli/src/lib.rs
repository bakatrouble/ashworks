//! `fdb` — Apache Flex Flash Player Debugger command-line front end
//! (`bin/fdb` equivalent), ported from SDK 4.16.1 `modules/debugger`
//! (`flex.tools.debugger.cli.DebugCLI`, protocol version "82").
//!
//! The library owns argument handling (`-unit`, `-fullname`/`-f`,
//! `-cd <path>`, `-p <port>`, `-ide`, `-lang <tag>`, bare URI ⇒
//! synthetic `run <uri>` line — `DebugCLI.processArgs`), the startup
//! banner, `.fdbinit` loading (cwd after `$HOME`; pushed so `$HOME`
//! runs first), and the `(fdb)` prompt loop. Session commands need a
//! live debug player; see `docs/workflow/fdb.md` for the wire
//! protocol and the `GATE-LIVE-PLAYER` gate.

pub mod commands;
pub(crate) mod extended;
pub(crate) mod faults;
pub(crate) mod halted;
pub mod help;
pub mod ids;
pub(crate) mod inspect;
pub(crate) mod offline;
pub mod protocol;
pub(crate) mod reader;
pub mod repl;
pub(crate) mod requests;
pub mod session;
pub(crate) mod session_repl;
pub mod state;
pub mod variables;

use std::io::BufRead as _;
use std::process::ExitCode;

/// Startup options parsed from argv (`processArgs`).
#[derive(Debug, Default)]
pub struct Startup {
    /// `-unit` unit-testing mode flag (recorded; no behavioural delta).
    pub unit: bool,
    /// `-fullname`/`-f` emacs layout mode.
    pub fullname: bool,
    /// `-cd <path>` initial working directory override.
    pub cd_path: Option<String>,
    /// `-p <port>` connect port override.
    pub connect_port: Option<u16>,
    /// `-ide` IDE mode flag.
    pub ide: bool,
    /// `-lang <tag>` locale tag (recorded; only English topics ship).
    pub lang: Option<String>,
    /// Bare URI arguments, each becoming a synthetic `run <uri>` line.
    pub run_lines: Vec<String>,
}

/// Parse argv following `processArgs`: `-` options consumed inline,
/// anything else is a URI to run. Unknown `-` options are reported on
/// `stderr` verbatim (`Unknown command-line argument: <arg>`).
pub fn parse_args(args: &[String], stderr: &mut dyn std::fmt::Write) -> Startup {
    let mut startup = Startup::default();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        index += 1;
        if let Some(option) = arg.strip_prefix('-') {
            match option {
                "unit" => startup.unit = true,
                "fullname" | "f" => startup.fullname = true,
                "ide" => startup.ide = true,
                "cd" => {
                    if index < args.len() {
                        startup.cd_path = Some(args[index].clone());
                        index += 1;
                    }
                }
                "p" => {
                    if index < args.len() {
                        startup.connect_port = args[index].parse().ok();
                        index += 1;
                    }
                }
                "lang" => {
                    if index < args.len() {
                        startup.lang = Some(args[index].clone());
                        index += 1;
                    }
                }
                _ => {
                    let _ = writeln!(stderr, "Unknown command-line argument: {arg}");
                }
            }
        } else {
            startup.run_lines.push(format!("run {arg}"));
        }
    }
    startup
}

/// Run one fdb invocation: banner, synthetic run lines, `.fdbinit`
/// files, then the interactive prompt loop over `input` lines.
/// Returns the process exit code (0 on `quit`/EOF).
pub fn run(
    args: &[String],
    input: &mut dyn Iterator<Item = String>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let startup = parse_args(args, stderr);
    let _ = write!(stdout, "{}", help::BANNER);
    let working_directory = startup.cd_path.clone().unwrap_or_else(|| {
        std::env::current_dir().map_or_else(
            |_| String::new(),
            |path| path.to_string_lossy().into_owned(),
        )
    });
    let mut state = state::CliState::new(working_directory);
    state.connect_port = startup.connect_port;

    // Input order (DebugCLI.main stack discipline): $HOME/.fdbinit,
    // then ./.fdbinit (only when cwd != $HOME), then synthetic
    // `run <uri>` lines from argv, then the keyboard stream.
    let mut queued: Vec<String> = Vec::new();
    if let Some(home) = home_dir()
        && let Some(lines) = read_lines(&home.join(".fdbinit"))
    {
        queued.extend(lines);
    }
    let cwd = std::env::current_dir().unwrap_or_default();
    if cwd != home_dir().unwrap_or_default()
        && let Some(lines) = read_lines(&cwd.join(".fdbinit"))
    {
        queued.extend(lines);
    }
    queued.extend(startup.run_lines.iter().cloned());

    let mut session = repl::Repl::new(state, stdout);
    session.run_lines(queued.into_iter(), input);
    ExitCode::SUCCESS
}

fn home_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(std::path::PathBuf::from)
}

fn read_lines(path: &std::path::Path) -> Option<Vec<String>> {
    let file = std::fs::File::open(path).ok()?;
    Some(
        std::io::BufReader::new(file)
            .lines()
            .map_while(Result::ok)
            .collect(),
    )
}
