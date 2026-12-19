//! `flex debug`: the modern front end for the legacy `fdb`
//! debugger (FLEX-308).
//!
//! The legacy argv grammar is `processArgs` in the legacy
//! adapter (`flex-sdk-cli` `fdb.rs`): `-unit`, `-fullname`/`-f`,
//! `-cd <path>`, `-p <port>`, `-ide`, `-lang <tag>`, and bare
//! URI arguments becoming synthetic `run <uri>` lines. The
//! modern spellings below are the same options in GNU form
//! (shorts `-f`/`-p` kept). The run mirrors the legacy
//! adapter's wiring over the `flex-fdb` library — startup
//! banner, initial working directory (`--cd` or the process
//! cwd), connect port, `.fdbinit` queueing (`$HOME` first,
//! then the cwd when different), synthetic run lines, then
//! the keyboard prompt loop — restated here because the
//! dependency-direction rule (FLEX-306) forbids importing
//! the legacy adapter. `-unit`/`-fullname`/`-ide`/`-lang`
//! are recorded with no behavioural delta, exactly as the
//! legacy adapter records them (only English help topics
//! ship).
//!
//! Unrepresented on the modern surface (listed explicitly):
//! unknown `-option` handling (the legacy adapter reports
//! `Unknown command-line argument: …` on stderr and
//! continues; clap rejects with exit 2 instead), silently
//! ignored missing values for `-cd`/`-p`/`-lang` (clap errors
//! instead), and the legacy `-f` emacs layout spelling as a
//! single-dash long (the `-f` short covers it).
//!
//! `--ws` (FLEX-312) switches the front end from the REPL to
//! the loopback WebSocket server in `flex-fdb`
//! (`ws_server`/`ws_handler`, see `docs/workflow/debug-ws.md`):
//! any `--ws*` flag serves instead of prompting, `-p` and the
//! first bare URI seed the defaults a parameterless `launch`
//! request uses, and the server runs until the process is
//! terminated. The legacy `fdb` binary has no equivalent and
//! is unchanged.

use std::process::ExitCode;

use clap::Args as ClapArgs;

/// `flex debug` arguments.
#[derive(Debug, ClapArgs)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one bool per independent legacy/modern CLI flag, mirroring the fdb option set"
)]
pub struct DebugArgs {
    /// Unit-testing mode flag (recorded; no behavioural delta).
    #[arg(long = "unit")]
    pub unit: bool,

    /// Emacs (`-fullname`) layout mode flag.
    #[arg(short = 'f', long = "fullname")]
    pub fullname: bool,

    /// Initial working directory override (`-cd`).
    #[arg(long = "cd", value_name = "PATH")]
    pub cd: Option<String>,

    /// Connect port override (`-p`).
    #[arg(short = 'p', long = "port", value_name = "PORT")]
    pub port: Option<u16>,

    /// IDE mode flag (`-ide`; recorded).
    #[arg(long = "ide")]
    pub ide: bool,

    /// Locale tag (`-lang`; recorded — only English topics ship).
    #[arg(long = "lang", value_name = "TAG")]
    pub lang: Option<String>,

    /// Player URIs to run (each becomes a synthetic `run <uri>`
    /// line before the prompt loop, as on the legacy binary).
    #[arg(value_name = "URI")]
    pub uris: Vec<String>,

    /// Serve the WebSocket debug API on loopback instead of
    /// the keyboard prompt loop (FLEX-312).
    #[arg(long = "ws")]
    pub ws: bool,

    /// WebSocket server bind port (default 7937; 0 = an
    /// ephemeral port, printed at startup). Implies `--ws`.
    #[arg(long = "ws-port", value_name = "PORT")]
    pub ws_port: Option<u16>,

    /// Optional WebSocket auth token (else the
    /// `FLEX_DEBUG_WS_TOKEN` environment variable, else open
    /// to local processes). Implies `--ws`.
    #[arg(long = "ws-token", value_name = "TOKEN")]
    pub ws_token: Option<String>,
}

/// Run `flex debug` over the injected keyboard lines (see
/// module docs for the wiring mirrored from the legacy
/// adapter).
pub(crate) fn run(
    args: &DebugArgs,
    input: &mut dyn Iterator<Item = String>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    if args.ws || args.ws_port.is_some() || args.ws_token.is_some() {
        return run_ws(args, stdout, stderr);
    }
    let _ = write!(stdout, "{}", flex_fdb::help::BANNER);
    let working_directory = args.cd.clone().unwrap_or_else(|| {
        std::env::current_dir().map_or_else(
            |_| String::new(),
            |path| path.to_string_lossy().into_owned(),
        )
    });
    let mut state = flex_fdb::state::CliState::new(working_directory);
    state.connect_port = args.port;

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
    queued.extend(args.uris.iter().map(|uri| format!("run {uri}")));

    let mut session = flex_fdb::repl::Repl::new(state, stdout);
    session.run_lines(queued.into_iter(), input);
    ExitCode::SUCCESS
}

/// `flex debug --ws`: serve the WebSocket API (FLEX-312)
/// until the process is terminated. Bind failure (the port
/// is taken) is the one startup error path and exits 1.
fn run_ws(
    args: &DebugArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let token = args.ws_token.clone().or_else(|| {
        std::env::var("FLEX_DEBUG_WS_TOKEN")
            .ok()
            .filter(|value| !value.is_empty())
    });
    let working_directory = std::env::current_dir().map_or_else(
        |_| String::new(),
        |path| path.to_string_lossy().into_owned(),
    );
    let mut config = flex_fdb::ws_server::WsConfig::loopback(
        args.ws_port.unwrap_or(7937),
        token,
        working_directory,
    );
    config.default_port = args.port;
    config.default_uri = args.uris.first().cloned();
    match flex_fdb::ws_server::WsServer::bind(config) {
        Ok(server) => {
            let addr = server
                .local_addr()
                .map_or_else(|_| "127.0.0.1:0".to_string(), |addr| addr.to_string());
            let _ = writeln!(stdout, "flex debug --ws listening on ws://{addr}");
            server.serve();
            ExitCode::SUCCESS
        }
        Err(error) => {
            let _ = writeln!(stderr, "flex debug --ws: {error}");
            ExitCode::FAILURE
        }
    }
}

fn home_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(std::path::PathBuf::from)
}

fn read_lines(path: &std::path::Path) -> Option<Vec<String>> {
    use std::io::BufRead as _;
    let file = std::fs::File::open(path).ok()?;
    Some(
        std::io::BufReader::new(file)
            .lines()
            .map_while(Result::ok)
            .collect(),
    )
}
