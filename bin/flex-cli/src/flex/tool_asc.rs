//! `flex asc`: the modern front end for the legacy `asc`
//! tool (FLEX-308).
//!
//! The legacy switch table is `macromedia.asc.embedding.Main`
//! as ported in `flex_sdk_cli::asc` (single-pass scan: each
//! filespec compiles with the switches accumulated up to its
//! token) over the typed [`flex_asc::options::Options`]. The
//! modern spellings below are the GNU/long forms of those
//! same switches (one-letter shorts kept: `-p`, `-i`, `-m`,
//! `-b`, `-f`, `-d`, `-O`); the parsed args become one
//! `Options` snapshot applied to every filespec and run
//! through the library's whole-job entry
//! (`flex_asc::run`, built for this front end), so compiled
//! output, diagnostics text and the compile-error exit
//! convention (errors are diagnostics, exit 0) are the
//! library's own. Switch-value validation that the legacy
//! scan deferred to help/crash paths (bad `-avmtarget`,
//! malformed `-config` vars, conflicting dialect flags) is a
//! clap error here (exit 2) — the modern surface's own shape.
//!
//! `--json` replaces stdout with a capture envelope
//! (`stdout` verbatim as a JSON string); stderr forwards
//! verbatim. The structured modes the compiler pipeline
//! offers do not exist in this library (its output is
//! listings/parse trees), so the envelope is the sensible
//! structured form.
//!
//! Unrepresented on the modern surface (listed explicitly):
//! per-filespec switch interleaving (a `-p` after a filespec
//! applies only to later files there; modern applies one
//! snapshot to all files), the numeric dialect spellings
//! (`-7`…`-11`, and `-0`), `-!` (use `--strict`), bare `-O2`
//! with no optimizer entries (the legacy crash shape), the
//! `-h`/help exit path (clap `--help`, exit 0), missing-value
//! JVM crash traces, and the empty-token crash trace.

use std::io::Write as _;
use std::process::ExitCode;

use clap::Args as ClapArgs;
use flex_asc::options::{Options, java_trim, parse_config_var};

use super::kit_bridge::FmtWriter;

/// Validate one `--config` value (`ns::name=value`,
/// `Main.parseConfigVar`) at the clap layer.
fn validate_config_var(value: &str) -> Result<String, String> {
    parse_config_var(value)
        .map(|_| value.to_string())
        .ok_or_else(|| format!("invalid config variable '{value}' (expected ns::name=value)"))
}

/// `flex asc` arguments.
#[derive(Debug, ClapArgs)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per Main switch; the struct mirrors the legacy asc surface"
)]
pub struct AscArgs {
    /// ActionScript source files to compile (`.as`/`.es`/`.js`).
    #[arg(value_name = "FILESPEC", required = true)]
    pub filespecs: Vec<String>,

    /// Write parse trees to the `.p` files (`-p`).
    #[arg(short = 'p', long = "parse-tree")]
    pub parse_tree: bool,

    /// Write intermediate code to the `.il` files (`-i`).
    #[arg(short = 'i', long = "instructions")]
    pub instructions: bool,

    /// Write avm+ assembly code to the `.il` files (`-m`;
    /// also enables `--instructions`, as the legacy `-m`).
    #[arg(short = 'm', long = "machinecode")]
    pub machinecode: bool,

    /// Emit a movie clip (`-movieclip`).
    #[arg(long = "movieclip")]
    pub movieclip: bool,

    /// Show bytecode byte counts (`-b`).
    #[arg(short = 'b', long = "show-bytes")]
    pub show_bytes: bool,

    /// Print the flow graph (`-f`; accepted, prints nothing —
    /// no emitter-call port exists, see `flex-asc` docs).
    #[arg(short = 'f', long = "flow")]
    pub flow: bool,

    /// Emit debug info into the bytecode (`-d`).
    #[arg(short = 'd', long = "debug-info")]
    pub debug_info: bool,

    /// Emit doc info into the bytecode (`-doc`).
    #[arg(long = "doc-info")]
    pub doc_info: bool,

    /// Emit metadata information into the bytecode (`-md`).
    #[arg(long = "emit-metadata")]
    pub metadata: bool,

    /// Treat undeclared variable/method access as errors
    /// (`-strict`).
    #[arg(long = "strict")]
    pub strict: bool,

    /// System-independent error/warning output (`-sanity`).
    #[arg(long = "sanity")]
    pub sanity: bool,

    /// Redirect error output to a logfile (`-log`).
    #[arg(long = "log")]
    pub log: bool,

    /// Warn on common ActionScript mistakes (`-warnings`,
    /// alias `-coach`).
    #[arg(long = "warnings", visible_alias = "coach")]
    pub warnings: bool,

    /// Use the AS3 class-based object model (`-AS3`).
    #[arg(long = "as3", conflicts_with_all = ["es", "es4"])]
    pub as3: bool,

    /// Use the ECMAScript edition 3 object model (`-ES`).
    #[arg(long = "es", conflicts_with = "es4")]
    pub es: bool,

    /// Use the ES4 object model (`-ES4`).
    #[arg(long = "es4")]
    pub es4: bool,

    /// Bytecode VM target version (`-avmtarget`; 1 is AVM1,
    /// 2 is AVM2).
    #[arg(long = "avm-target", value_name = "N", value_parser = ["1", "2"])]
    pub avm_target: Option<String>,

    /// Produce an optimized ABC file (`-O`).
    #[arg(short = 'O', long = "optimize")]
    pub optimize: bool,

    /// Optimizer config `name=value` (repeatable; legacy
    /// `-O2name=value` attached form).
    #[arg(long = "optimizer-config", value_name = "NAME=VALUE")]
    pub optimizer_configs: Vec<String>,

    /// Emit future ABC (`-abcfuture`).
    #[arg(long = "future-abc")]
    pub future_abc: bool,

    /// Include the specified file (repeatable; legacy `-in`).
    #[arg(long = "include", value_name = "PATH")]
    pub include: Vec<String>,

    /// Make the packages in the specified file available for
    /// import (repeatable; legacy `-import`).
    #[arg(long = "import", value_name = "PATH")]
    pub import: Vec<String>,

    /// Configuration value `ns::name=value` (repeatable;
    /// legacy `-config`).
    #[arg(long = "config", value_name = "NS::NAME=VALUE", value_parser = validate_config_var)]
    pub config: Vec<String>,

    /// Automatically use a namespace (repeatable; legacy `-use`).
    #[arg(long = "use", value_name = "NAMESPACE")]
    pub use_namespaces: Vec<String>,

    /// Language for output strings (`EN|FR|DE|IT|ES|JP|KR|CN|TW`;
    /// legacy `-language`).
    #[arg(long = "language", value_name = "TAG")]
    pub language: Option<String>,

    /// Emit a SWF file (`classname,width,height[,fps]`; legacy
    /// `-swf`; a `-g` substring enables debug info, as there).
    #[arg(long = "swf", value_name = "CLASS,W,H[,FPS]")]
    pub swf: Option<String>,

    /// Emit an EXE projector file (legacy `-exe`).
    #[arg(long = "exe", value_name = "PATH")]
    pub exe: Option<String>,

    /// Test mode: accept the invocation without compiling
    /// (legacy `-t`).
    #[arg(long = "test")]
    pub test: bool,

    /// Replace stdout with a JSON capture envelope (stderr
    /// forwards verbatim).
    #[arg(long)]
    pub json: bool,

    /// Diagnostics render format (modern `flex` surface,
    /// FLEX-325; consumed by this front end, never forwarded
    /// to the library argv).
    #[arg(long = "diagnostics-format", value_name = "format", value_parser = ["pretty", "short", "json", "text"])]
    pub diagnostics_format: Option<String>,
}

/// The typed `Options` snapshot for one modern invocation
/// (see module docs for the switch mapping).
fn options(args: &AscArgs) -> Options {
    let swf_options = args.swf.clone().unwrap_or_default();
    Options {
        show_parsetrees: args.parse_tree,
        show_instructions: args.instructions || args.machinecode,
        show_machinecode: args.machinecode,
        show_bytes: args.show_bytes,
        show_flow: args.flow,
        // Legacy `-swf` rule: a `-g` substring anywhere in the
        // spec turns debug info on (Main.java).
        emit_debug_info: args.debug_info || swf_options.contains("-g"),
        emit_doc_info: args.doc_info,
        emit_metadata: args.metadata,
        make_movieclip: args.movieclip,
        lint_mode: args.warnings,
        use_static_semantics: args.strict,
        sanity_mode: args.sanity,
        log: args.log,
        dialect: if args.as3 {
            10
        } else if args.es4 {
            11
        } else {
            9
        },
        target: args
            .avm_target
            .as_deref()
            .and_then(|v| v.parse().ok())
            .unwrap_or(2),
        optimize: args.optimize,
        future_abc: args.future_abc,
        swf_options,
        language: args.language.clone().unwrap_or_else(|| "EN".to_string()),
        avmplus_exe: args.exe.clone(),
        include_filespecs: args.include.clone(),
        import_filespecs: args
            .import
            .iter()
            .map(|v| java_trim(v).to_string())
            .collect(),
        use_namespaces: args
            .use_namespaces
            .iter()
            .map(|v| java_trim(v).to_string())
            .collect(),
        config_vars: args
            .config
            .iter()
            .filter_map(|v| parse_config_var(v))
            .collect(),
        optimizer_configs: if args.optimizer_configs.is_empty() {
            None
        } else {
            Some(
                args.optimizer_configs
                    .iter()
                    .map(|entry| match entry.split_once('=') {
                        Some((name, value)) => (name.to_string(), value.to_string()),
                        None => (entry.clone(), String::new()),
                    })
                    .collect(),
            )
        },
        ..Options::default()
    }
}

/// Run `flex asc` through the `flex-asc` whole-job runner.
pub(crate) fn run(
    args: &AscArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: super::diag_render::ModernDiag,
) -> ExitCode {
    let snapshot = options(args);
    let files: Vec<(String, Options)> = if args.test {
        Vec::new()
    } else {
        args.filespecs
            .iter()
            .map(|f| (f.clone(), snapshot.clone()))
            .collect()
    };
    if args.json {
        let mut captured_out: Vec<u8> = Vec::new();
        let mut captured_err: Vec<u8> = Vec::new();
        let os_args: Vec<std::ffi::OsString> = Vec::new();
        let mut inv = flex_cli_kit::Invocation::new(os_args, &mut captured_out, &mut captured_err);
        let (format, color) = diag.kit();
        inv.set_report_format(format, color);
        let code = flex_asc::run(&mut inv, &files).as_u8();
        let out_text = String::from_utf8_lossy(&captured_out).into_owned();
        let err_text = String::from_utf8_lossy(&captured_err).into_owned();
        let _ = write!(stderr, "{err_text}");
        super::kit_bridge::write_json_stdout(
            stdout,
            &serde_json::json!({
                "tool": "asc",
                "success": code == 0,
                "exit_code": code,
                "stdout": out_text,
            }),
        );
        return ExitCode::from(code);
    }
    let mut out = FmtWriter::new(stdout);
    let mut err = FmtWriter::new(stderr);
    let mut inv = flex_cli_kit::Invocation::new(Vec::new(), &mut out, &mut err);
    let (format, color) = diag.kit();
    inv.set_report_format(format, color);
    let code = flex_asc::run(&mut inv, &files);
    let _ = out.flush();
    let _ = err.flush();
    code.into()
}
