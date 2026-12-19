//! Modern clap `Command` built from the same table rows, and
//! extraction of its matches back into a [`ConfigBuffer`]. This
//! is the runtime-builder variant of what the derive emits as
//! `clap::Args` codegen (`clap_gen.rs`): one `Arg` per row,
//! modern long from the row, legacy compat as a hidden alias,
//! tri-state bools as `0..=1` + `require_equals`, `-jobs` with
//! `default_missing_value("auto")`, lists as `Append`.

use clap::{Arg, ArgAction, Command};

use crate::buffer::{ConfigBuffer, ParseError, Source, Value};
use crate::def::{OptionDef, ValueKind};

/// Build the modern command for `table` (rows without a modern
/// spelling are legacy-only and skipped).
pub fn modern_command(table: &[OptionDef]) -> Command {
    let mut cmd = Command::new("flex-spike").disable_version_flag(true).arg(
        Arg::new("file-spec")
            .value_name("file-spec")
            .action(ArgAction::Append)
            .num_args(0..),
    );
    for def in table {
        if def.skip {
            continue;
        }
        let Some(modern) = def.modern else { continue };
        let mut arg = Arg::new(def.id)
            .long(modern)
            .help(def.help)
            .value_names(def.value_names.iter().copied());
        for spelling in def.spellings() {
            if spelling != modern {
                arg = arg.alias(spelling);
            }
        }
        if let Some(short) = def.short {
            arg = arg.short(short);
        }
        arg = match def.kind {
            ValueKind::TriBool => arg
                .value_parser(clap::value_parser!(bool))
                .num_args(0..=1)
                .require_equals(true)
                .default_missing_value("true"),
            ValueKind::OptionalAutoString => arg
                .num_args(0..=1)
                .require_equals(true)
                .default_missing_value(def.default_missing.unwrap_or("auto")),
            ValueKind::OptionalString => arg.num_args(0..=1),
            ValueKind::ListString => arg.num_args(0..=1).action(ArgAction::Append),
            ValueKind::SingleString => {
                if def.possible.is_empty() {
                    arg
                } else {
                    arg.value_parser(clap::builder::PossibleValuesParser::new(
                        def.possible.iter().copied(),
                    ))
                }
            }
        };
        cmd = cmd.arg(arg);
    }
    cmd
}

/// Extract modern-command matches into a buffer at the
/// [`Source::Cli`] layer. Presence (including bare optional
/// occurrences with no value) is read from `value_source`, the
/// same signal the derive's extraction loses for compc's
/// bare `-strict` shape.
pub fn buffer_from_matches(
    table: &[OptionDef],
    matches: &clap::ArgMatches,
) -> Result<ConfigBuffer, ParseError> {
    let mut buffer = ConfigBuffer::new();
    for def in table {
        if def.skip || def.modern.is_none() {
            continue;
        }
        let present = matches.value_source(def.id) == Some(clap::parser::ValueSource::CommandLine);
        if !present {
            continue;
        }
        match def.kind {
            ValueKind::TriBool => {
                let b = matches.get_one::<bool>(def.id).copied().unwrap_or(true);
                buffer.set(def, Value::Bool(b), Source::Cli);
            }
            ValueKind::SingleString | ValueKind::OptionalString | ValueKind::OptionalAutoString => {
                match matches.get_one::<String>(def.id) {
                    Some(s) => buffer.set(def, Value::Str(s.clone()), Source::Cli),
                    None => buffer.set(def, Value::PresentNoValue, Source::Cli),
                }
            }
            ValueKind::ListString => {
                let values: Vec<String> = matches
                    .get_many::<String>(def.id)
                    .map(|v| v.cloned().collect())
                    .unwrap_or_default();
                for value in values {
                    buffer.push_list_occurrence(def, Some(value), false, Source::Cli);
                }
                if matches.get_many::<String>(def.id).is_none() {
                    buffer.push_list_occurrence(def, None, false, Source::Cli);
                }
            }
        }
    }
    if let Some(positionals) = matches.get_many::<String>("file-spec") {
        for positional in positionals {
            buffer.push_positional(positional.clone());
        }
    }
    Ok(buffer)
}

/// Parse modern argv (without the program name) end to end.
pub fn parse_modern(table: &[OptionDef], argv: &[String]) -> Result<ConfigBuffer, ParseError> {
    let cmd = modern_command(table);
    let matches = cmd
        .try_get_matches_from(std::iter::once("flex-spike".to_string()).chain(argv.iter().cloned()))
        .map_err(|e| ParseError::UnknownVariable(e.to_string()))?;
    buffer_from_matches(table, &matches)
}
