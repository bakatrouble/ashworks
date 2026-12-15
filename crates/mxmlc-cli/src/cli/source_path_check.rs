//! CLI `-source-path` validation (`CompilerConfiguration.cfgSourcePath`).

use super::config_args::mxmlc_args::MxmlcArgs;
use super::validate::{CliError, absolutize};

/// `-source-path` / `-compiler.source-path` entries, expanded per
/// locale (`CompilerConfiguration.cfgSourcePath` /
/// `expandLocaleToken`, `CompilerConfiguration.java:263-300,1987-2019`):
/// a missing expansion fails `CannotOpen` during token expansion
/// (`unable to open '{expanded}'`, before any directory check), an
/// existing file fails `NotDirectory` afterwards. `{locale}` elements
/// expand to nothing when no locales are configured.
pub(crate) fn check_source_path(args: &MxmlcArgs, locales: &[String]) -> Option<CliError> {
    let mut pieces: Vec<String> = Vec::new();
    for value in args
        .paths
        .source_path
        .iter()
        .chain(args.paths.compiler_source_path.iter())
    {
        for piece in value.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            if piece.contains("{locale}") {
                for locale in locales {
                    pieces.push(piece.replace("{locale}", locale));
                }
            } else {
                pieces.push(piece.to_string());
            }
        }
    }
    let pieces: Vec<&str> = pieces
        .iter()
        .map(String::as_str)
        .filter(|p| !p.contains('{'))
        .collect();
    for piece in &pieces {
        if !std::path::Path::new(piece).exists() {
            return Some(CliError {
                source: "command line".to_string(),
                body: format!("unable to open '{piece}'"),
            });
        }
    }
    for piece in &pieces {
        if std::path::Path::new(piece).is_file() {
            let shown = absolutize(piece);
            return Some(CliError {
                source: "command line".to_string(),
                body: format!("'{shown}' is not a directory"),
            });
        }
    }
    None
}
