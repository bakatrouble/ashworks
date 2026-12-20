//! Legacy-argv detection for the folded standalone tools
//! (`digest` / `font` / `deps`): whether the tokens after
//! the subcommand use spellings the modern clap surface
//! does not represent — the former `digest` / `fontswf` /
//! `swcdepends` binaries' argv, forwarded verbatim to the
//! tool libraries by each `tool_*` module's `run_legacy`.
//! Modern invocations (GNU spellings, real clap `--help`)
//! never match, so they parse on the modern surface as
//! before.

/// Whether `argv` (the tokens after `subcommand`) uses
/// legacy spellings for that tool.
pub(crate) fn is_legacy_argv(subcommand: &str, argv: &[String]) -> bool {
    match subcommand {
        "digest" => argv.iter().any(|token| digest_token(token)),
        "font" | "fontswf" => argv.iter().any(|token| font_token(token)),
        "deps" | "swcdepends" => deps_argv(argv),
        _ => false,
    }
}

/// One legacy `digest` token: `+token` definitions,
/// single-dash flags (`-rsl-file`, `-help`, `-signed`, …),
/// dotted `--digest.*` forms, and the GNU-only legacy
/// `--rsl-file` / `--version` names. Modern tokens
/// (`--swc-path`, `--signed`, `--json`,
/// `--diagnostics-format`, `--help`, positionals) never
/// match.
fn digest_token(token: &str) -> bool {
    if token == "--" || token.starts_with('+') {
        return true;
    }
    if token.starts_with('-') && !token.starts_with("--") {
        return token.len() > 1;
    }
    if let Some(rest) = token.strip_prefix("--") {
        let name = rest.split('=').next().unwrap_or(rest);
        return name.contains('.') || matches!(name, "rsl-file" | "version");
    }
    false
}

/// One legacy `fontswf` token: single-dash long forms
/// (`-bold`, `-aaa`, `-help`, …; anything longer than a
/// one-letter short) and the `--aaa` / `--h` / `--3` /
/// `--4` long names. Modern tokens (GNU longs, the
/// one-letter shorts alone, `--help`, positionals) never
/// match.
fn font_token(token: &str) -> bool {
    if token.starts_with('-') && !token.starts_with("--") {
        return token.len() > 2;
    }
    if let Some(rest) = token.strip_prefix("--") {
        let name = rest.split('=').next().unwrap_or(rest);
        return matches!(name, "aaa" | "h" | "3" | "4");
    }
    false
}

/// Full `swcdepends` variable names with a modern spelling
/// in `tool_deps` (its `legacy_argv` mapping plus the
/// invocation tokens): a `--name` resolving to one of these
/// parses on the modern surface; any other schema name is
/// legacy-only.
const REPRESENTED: &[&str] = &[
    "flexlib",
    "configname",
    "target-player",
    "load-config",
    "compiler.library-path",
    "compiler.external-library-path",
    "compiler.source-path",
    "compiler.locale",
    "compiler.theme",
    "compiler.include-libraries",
    "runtime-shared-library-path",
    "static-link-runtime-shared-libraries",
    "dependency.show-external-classes",
    "dependency.show-types",
    "dependency.types",
    "dependency.show-swcs",
    "dependency.minimize-dependency-set",
    "warnings",
    "dump-config",
];

/// Modern value-taking longs whose separate value token
/// the scan must skip (the optional-value booleans take
/// values only via `=` under clap, so they never consume
/// the next token).
const VALUE_TAKING: &[&str] = &[
    "flexlib",
    "configname",
    "target-player",
    "load-config",
    "library-path",
    "external-library-path",
    "source-path",
    "locale",
    "theme",
    "include-libraries",
    "runtime-shared-library-path",
    "types",
    "show-swcs",
    "dump-config",
    "diagnostics-format",
];

/// One legacy `swcdepends` token: `+token` definitions,
/// single-dash flags, dotted `--compiler.*` forms, and
/// `--name` forms of schema variables outside
/// [`REPRESENTED`]. Modern-only spellings (`--help`,
/// `--json`, `--diagnostics-format`) never match.
fn deps_token(token: &str) -> bool {
    if token == "--" || token.starts_with('+') {
        return true;
    }
    if token.starts_with('-') && !token.starts_with("--") {
        return token.len() > 1;
    }
    if let Some(rest) = token.strip_prefix("--") {
        let name = rest.split('=').next().unwrap_or(rest);
        if matches!(name, "help" | "json" | "diagnostics-format") {
            return false;
        }
        if name.contains('.') {
            return true;
        }
        let full = flex_swc_deps::config::resolve_alias(name);
        let known = full != name
            || flex_swc_deps::config::SCHEMA
                .iter()
                .any(|row| row.0 == name);
        return known && !REPRESENTED.contains(&full.as_str());
    }
    false
}

/// Legacy `swcdepends` argv scan: any legacy token, or a
/// bare positional token (the modern surface has no
/// positional, so an unconsumed non-flag token is a legacy
/// default argument). Value-taking modern longs skip
/// their separate value.
fn deps_argv(argv: &[String]) -> bool {
    let mut index = 0;
    while index < argv.len() {
        let token = &argv[index];
        if deps_token(token) {
            return true;
        }
        if let Some(rest) = token.strip_prefix("--")
            && !rest.contains('=')
            && VALUE_TAKING.contains(&rest)
        {
            index += 2;
            continue;
        }
        if !token.starts_with('-') {
            return true;
        }
        index += 1;
    }
    false
}
