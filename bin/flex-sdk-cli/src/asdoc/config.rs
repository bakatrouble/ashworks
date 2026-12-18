//! Configuration layering for `asdoc`: `+token` extraction,
//! token expansion, and `-load-config` resolution through
//! `flex-config` (the shared mxmlc pipeline subset), following
//! the `compc-cli` pattern.
//!
//! Java order (`Mxmlc.processConfiguration`, `Mxmlc.java:587-713`):
//! first CLI parse (peek `flexlib`/`configname`/`load-config`) →
//! load each `-load-config` file (default
//! `${flexlib}/${configname}-config.xml` from baked-in defaults) →
//! CLI re-parsed on top → commit → `validate()`. This port runs
//! its own validation before the load (documented ordering
//! divergence) and layers only the covered `flex-config` subset
//! (`compiler.library-path` reaches the pipeline; other sections
//! are parsed by the shared resolver and ignored here).

use flex_config::{CliOverrides, FlexConfig, TokenContext};

use crate::asdoc::args::AsdocArgs;

/// Filtered argv and the `(name, value)` token definitions found.
pub type PlusTokens = (Vec<String>, Vec<(String, String)>);

/// Split `+name[=value]` / `++name[=value]` token definitions out
/// of the raw argv (before `--`), mirroring `CommandLineConfigurator`
/// START mode (`CommandLineConfigurator.java:104-140`): bare
/// `+name` consumes the next token as its value; no consumable
/// next token is the `no value provided for token` error.
/// `flexlib`/`configname` stay in the argv for their normalize
/// paths. Returns `(filtered_argv, tokens_in_argv_order)`.
pub fn extract_plus_tokens(raw: &[String]) -> Result<PlusTokens, String> {
    let mut filtered: Vec<String> = Vec::with_capacity(raw.len());
    let mut tokens: Vec<(String, String)> = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        let arg = &raw[i];
        if arg == "--" {
            filtered.extend(raw[i..].iter().cloned());
            break;
        }
        let Some((name, value)) = parse_plus_token(arg) else {
            filtered.push(arg.clone());
            i += 1;
            continue;
        };
        if name == "flexlib" || name == "configname" {
            filtered.push(arg.clone());
            i += 1;
            continue;
        }
        if let Some(value) = value {
            tokens.push((name, value));
            i += 1;
        } else {
            let Some(next) = raw
                .get(i + 1)
                .filter(|a| !a.starts_with('-') && !a.starts_with('+'))
            else {
                return Err(name);
            };
            tokens.push((name, next.clone()));
            i += 2;
        }
    }
    Ok((filtered, tokens))
}

fn parse_plus_token(arg: &str) -> Option<(String, Option<String>)> {
    let rest = arg.strip_prefix('+')?;
    let rest = rest.strip_prefix('+').unwrap_or(rest);
    if rest.is_empty() {
        return None;
    }
    match rest.split_once('=') {
        Some((name, value)) => Some((name.to_string(), Some(value.to_string()))),
        None => Some((rest.to_string(), None)),
    }
}

/// Resolve the token context: `-flexlib`/`+flexlib` >
/// `$FLEX_HOME/frameworks` > `"."`; configname defaults to
/// `"flex"` (`flex_config::compat`, as in `compc-cli`).
#[must_use]
pub fn token_context(args: &AsdocArgs, custom: &[(String, String)]) -> TokenContext {
    let home = std::env::var("FLEX_HOME").ok();
    let flexlib = flex_config::compat::resolve_flexlib(args.flexlib.as_deref(), home.as_deref());
    let configname = args
        .configname
        .clone()
        .unwrap_or_else(flex_config::compat::default_configname);
    TokenContext::new(flexlib, configname).with_custom_tokens(custom.to_vec())
}

/// Expand `${token}` sequences (depth-limited, unknown tokens
/// left verbatim — the strict reference walker rejects them;
/// documented gap) in the path-valued CLI variables.
pub fn expand_args(args: &mut AsdocArgs, tokens: &TokenContext) {
    for list in [
        &mut args.doc_sources,
        &mut args.source_path,
        &mut args.library_path,
        &mut args.external_library_path,
        &mut args.exclude_sources,
        &mut args.load_config,
    ] {
        for value in list.iter_mut() {
            *value = flex_config::expand_tokens(value, tokens);
        }
    }
    for value in [
        &mut args.output,
        &mut args.templates_path,
        &mut args.examples_path,
        &mut args.package_description_file,
        &mut args.flexlib,
    ]
    .into_iter()
    .flatten()
    {
        *value = flex_config::expand_tokens(value, tokens);
    }
    for value in &mut args.namespaces {
        *value = flex_config::expand_tokens(value, tokens);
    }
}

/// Absolute path without symlink resolution (`File.getAbsolutePath`).
#[must_use]
pub fn absolutize(path: &str) -> String {
    let path_ref = std::path::Path::new(path);
    if path_ref.is_absolute() {
        return path.to_string();
    }
    std::env::current_dir().map_or_else(
        |_| path.to_string(),
        |cwd| cwd.join(path_ref).to_string_lossy().into_owned(),
    )
}

/// Load the `-load-config` layers (the default
/// `${flexlib}/${configname}-config.xml`, or the explicit files),
/// print the reference `Loading configuration file …` lines, and
/// resolve the covered subset. A missing *default* config only
/// warns (hermetic runs without an SDK tree); a missing explicit
/// file is the `unable to open` configuration error.
///
/// Returns the resolved `compiler.library-path` (CLI wins over
/// file layers). `Err(line)` is the full stderr error line.
pub fn resolve_library_path(
    args: &AsdocArgs,
    tokens: &TokenContext,
    stdout: &mut dyn std::fmt::Write,
    _stderr: &mut dyn std::fmt::Write,
) -> Result<Vec<String>, String> {
    let mut paths: Vec<(String, bool)> = Vec::new();
    if args.load_config.is_empty() {
        paths.push((tokens.default_config_path(), false));
    } else {
        paths.extend(args.load_config.iter().map(|p| (p.clone(), true)));
    }
    let mut texts: Vec<String> = Vec::new();
    let mut loaded: Vec<String> = Vec::new();
    for (path, explicit) in &paths {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                loaded.push(path.clone());
                texts.push(text);
            }
            Err(e) if !explicit && e.kind() == std::io::ErrorKind::NotFound => {
                // Hermetic runs without an SDK tree: baked-in
                // defaults only. The reference always ships
                // `flex-config.xml`; this silence keeps reference
                // error shapes clean (documented divergence).
                let _ = e;
            }
            Err(_) => {
                return Err(format!("command line: Error: unable to open '{path}'"));
            }
        }
    }
    for path in &loaded {
        let _ = writeln!(stdout, "Loading configuration file {}", absolutize(path));
    }
    let overrides = CliOverrides {
        library_path: (!args.library_path.is_empty()).then(|| args.library_path.clone()),
        ..CliOverrides::default()
    };
    let refs: Vec<(&str, &TokenContext)> = texts.iter().map(|t| (t.as_str(), tokens)).collect();
    let config = FlexConfig::resolve(&refs, &overrides).map_err(|e| format!("Error: {e}"))?;
    Ok(config.compiler.library_path.value)
}
