//! `ashworks inspect` command line via `clap` derive: subcommands
//! `dump`/`diff`/`linked`/`swc dump`/`swc diff` over one shared leaf flag set
//! (`--tags`/`--abc`/`--abc-symbolic`/`--json`/`--help`), matching the
//! pre-clap parser's acceptance exactly (the shared set is accepted at
//! every leaf; irrelevant flags are ignored downstream). Help/usage
//! text, error wording and exit codes are rendered by the caller
//! (`super::run`) from [`ParseFailure`], so clap's own messages never
//! reach stdio. Repeated boolean flags stay accepted (`Count` action),
//! as the hand-rolled parser allowed.

use clap::error::ErrorKind;
use clap::{Args, Parser, Subcommand};

use crate::dump::{AbcSection, DumpOptions};

/// One leaf invocation (`dump`/`diff`/`swc dump`/`swc diff`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeafInvocation {
    /// File arguments, in order (count-checked by the caller).
    pub files: Vec<String>,
    /// Dump section flags.
    pub options: DumpOptions,
    /// `--help`/`-h` present at this leaf.
    pub help: bool,
    /// `--root <def>` values (why-linked roots; ignored by dump/diff,
    /// like the rest of the shared leaf flag set).
    pub roots: Vec<String>,
}

/// Parsed command (help-at-top and errors are [`ParseFailure`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParsedCommand {
    /// `dump <file.swf> [flags]`
    Dump(LeafInvocation),
    /// `diff <a.swf> <b.swf> [flags]`
    Diff(LeafInvocation),
    /// `linked <report.xml> [--root <def>]... [flags]`
    Linked(LeafInvocation),
    /// `swc dump <file.swc> [flags]`
    SwcDump(LeafInvocation),
    /// `swc diff <a.swc> <b.swc> [flags]`
    SwcDiff(LeafInvocation),
}

/// Argument failure, rendered by `super::run` in the pre-clap wording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseFailure {
    /// No command token (usage to stderr, exit 2).
    Empty,
    /// `--help`/`-h` at the top or `swc` level (usage to stdout, exit 0).
    Help,
    /// Unknown command token (`swc` selects the level's prefix).
    UnknownCommand {
        /// The offending token, as typed.
        name: String,
        /// `true` for the `swc` subcommand level.
        swc: bool,
    },
    /// Unknown option at a leaf; the caller adds the leaf prefix.
    UnknownOption(String),
}

#[derive(Debug, Parser)]
#[command(
    name = "ashworks-inspect",
    disable_help_flag = true,
    disable_version_flag = true,
    arg_required_else_help = false
)]
struct Cli {
    /// Print usage (manual `ashworks inspect --help`).
    #[arg(short = 'h', long = "help", action = clap::ArgAction::Count)]
    help: u8,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// List one SWF (or an auto-detected SWC).
    Dump(Leaf),
    /// Semantically compare two SWFs (or SWCs).
    Diff(Leaf),
    /// Why-linked size/dependency analysis of a saved link-report XML.
    Linked(Leaf),
    /// SWC archive commands.
    Swc(SwcArgs),
}

#[derive(Debug, Args)]
#[command(disable_help_flag = true, disable_version_flag = true)]
struct SwcArgs {
    /// Print usage (manual `ashworks inspect swc --help`).
    #[arg(short = 'h', long = "help", action = clap::ArgAction::Count)]
    help: u8,
    #[command(subcommand)]
    command: Option<SwcCommand>,
}

#[derive(Debug, Subcommand)]
enum SwcCommand {
    /// List one SWC archive.
    Dump(Leaf),
    /// Compare two SWC archives.
    Diff(Leaf),
}

/// Shared leaf surface: flags plus file positionals.
#[derive(Debug, Default, Args)]
#[command(disable_help_flag = true, disable_version_flag = true)]
struct Leaf {
    #[command(flatten)]
    flags: LeafFlags,
    /// Input file(s); the count is checked by the caller.
    #[arg(value_name = "file")]
    files: Vec<String>,
}

#[derive(Debug, Default, Args)]
struct LeafFlags {
    /// Print the tag stream section.
    #[arg(long = "tags", action = clap::ArgAction::Count)]
    tags: u8,
    /// Print the ABC summary section.
    #[arg(long = "abc", action = clap::ArgAction::Count)]
    abc: u8,
    /// Print the symbolic ABC section (wins over `--abc`).
    #[arg(long = "abc-symbolic", action = clap::ArgAction::Count)]
    abc_symbolic: u8,
    /// Print the disassembly section (AVM1 actions + AVM2 ABC,
    /// wins over `--abc-symbolic`/`--abc`).
    #[arg(long = "disasm", action = clap::ArgAction::Count)]
    disasm: u8,
    /// Append per-instruction stack/scope stats in the
    /// disassembly section (only affects `--disasm` text).
    #[arg(long = "disasm-stats", action = clap::ArgAction::Count)]
    disasm_stats: u8,
    /// Print JSON instead of text.
    #[arg(long = "json", action = clap::ArgAction::Count)]
    json: u8,
    /// Why-linked root def/script name (repeatable; `linked` only).
    #[arg(long = "root", value_name = "def")]
    roots: Vec<String>,
    /// Print usage (manual `-h`/`--help` at this leaf).
    #[arg(short = 'h', long = "help", action = clap::ArgAction::Count)]
    help: u8,
}

impl Leaf {
    fn into_leaf(self) -> LeafInvocation {
        // Disasm wins over symbolic over summary regardless of
        // flag order (the pre-clap `parse_flags` rule, extended).
        let abc = if self.flags.disasm > 0 {
            AbcSection::Disasm
        } else if self.flags.abc_symbolic > 0 {
            AbcSection::Symbolic
        } else if self.flags.abc > 0 {
            AbcSection::Summary
        } else {
            AbcSection::Off
        };
        LeafInvocation {
            files: self.files,
            options: DumpOptions {
                tags: self.flags.tags > 0,
                abc,
                disasm_stats: self.flags.disasm_stats > 0,
                json: self.flags.json > 0,
            },
            help: self.flags.help > 0,
            roots: self.flags.roots,
        }
    }
}

/// Parse argv (without the program name) into a [`ParsedCommand`].
pub fn parse_argv(args: &[String]) -> Result<ParsedCommand, ParseFailure> {
    let command_line = std::iter::once("ashworks-inspect".to_string()).chain(args.iter().cloned());
    match Cli::try_parse_from(command_line) {
        Ok(cli) => parsed_of(cli),
        Err(error) => Err(classify(args, &error)),
    }
}

fn parsed_of(cli: Cli) -> Result<ParsedCommand, ParseFailure> {
    if cli.help > 0 {
        return Err(ParseFailure::Help);
    }
    match cli.command {
        None => Err(ParseFailure::Empty),
        Some(Command::Dump(leaf)) => Ok(ParsedCommand::Dump(leaf.into_leaf())),
        Some(Command::Diff(leaf)) => Ok(ParsedCommand::Diff(leaf.into_leaf())),
        Some(Command::Linked(leaf)) => Ok(ParsedCommand::Linked(leaf.into_leaf())),
        Some(Command::Swc(swc)) => {
            if swc.help > 0 {
                return Err(ParseFailure::Help);
            }
            match swc.command {
                None => Err(ParseFailure::Empty),
                Some(SwcCommand::Dump(leaf)) => Ok(ParsedCommand::SwcDump(leaf.into_leaf())),
                Some(SwcCommand::Diff(leaf)) => Ok(ParsedCommand::SwcDiff(leaf.into_leaf())),
            }
        }
    }
}

/// The leaf prefix for an unknown-option line, from the raw tokens
/// (mirrors the dispatch the pre-clap parser performed).
#[must_use]
pub fn leaf_prefix(args: &[String]) -> &'static str {
    match (
        args.first().map(String::as_str),
        args.get(1).map(String::as_str),
    ) {
        (Some("swc"), Some("dump")) => "ashworks inspect swc dump",
        (Some("swc"), Some("diff")) => "ashworks inspect swc diff",
        (Some("dump"), _) => "ashworks inspect dump",
        (Some("diff"), _) => "ashworks inspect diff",
        (Some("linked"), _) => "ashworks inspect linked",
        _ => "ashworks inspect",
    }
}

fn classify(args: &[String], error: &clap::Error) -> ParseFailure {
    let msg = error.render().to_string();
    let swc_level = args.first().is_some_and(|a| a == "swc");
    if error.kind() == ErrorKind::InvalidSubcommand {
        let fallback = if swc_level { args.get(1) } else { args.first() };
        let name = quoted_after(&msg, "unrecognized subcommand")
            .or_else(|| fallback.cloned())
            .unwrap_or_default();
        return ParseFailure::UnknownCommand {
            name,
            swc: swc_level,
        };
    }
    let token = quoted_after(&msg, "unexpected argument")
        .or_else(|| args.iter().find(|a| a.starts_with('-')).cloned())
        .unwrap_or_default();
    let at_leaf = matches!(
        (
            args.first().map(String::as_str),
            args.get(1).map(String::as_str)
        ),
        (Some("dump" | "diff" | "linked"), _) | (Some("swc"), Some("dump" | "diff"))
    );
    if at_leaf {
        ParseFailure::UnknownOption(token)
    } else {
        ParseFailure::UnknownCommand {
            name: token,
            swc: swc_level,
        }
    }
}

/// First `'...'`-quoted span after `marker` in a clap error rendering.
fn quoted_after(msg: &str, marker: &str) -> Option<String> {
    let at = msg.find(marker)?;
    let rest = &msg[at..];
    let open = rest.find('\'')?;
    let after = &rest[open + 1..];
    let close = after.find('\'')?;
    Some(after[..close].to_string())
}
