//! Java argv normalization, originally in `mxmlc-cli` (`cli/args.rs`),
//! via slice 1's `flex-config-cli`, now here with behavior identical
//! to the original: single-dash long spellings (`-output=x`,
//! `-compiler.debug`) are rewritten to the two-dash forms clap
//! expects, Java `+=` append markers are stripped, and the scalar
//! `+flexlib` / `+configname` tokens map to `--flexlib` /
//! `--configname`. Unknown spellings pass through and fail as clap
//! errors, exactly as before. This generic runtime lives in
//! `flex-config`, not the `flex-config-derive` proc-macro crate: a
//! proc-macro crate cannot export runtime items for downstream
//! code to call (see `group.rs`); `mxmlc-cli` (and later `compc-cli`
//! via [`normalize_with_flags`]) consume it from here.

/// Long flags the Java launcher spells with one dash (`mxmlc` table,
/// copied verbatim from `mxmlc-cli/src/cli/args.rs`).
pub const JAVA_LONG_FLAGS: &[&str] = &[
    "version",
    "help",
    "load-config",
    "project",
    "flexlib",
    "configname",
    "output",
    "target-player",
    "swf-version",
    "dump-config",
    "link-report",
    "diagnostics-format",
    "diagnostics-output",
    "debug",
    "optimize",
    "strict",
    "accessible",
    "source-path",
    "locale",
    "theme",
    "namespace",
    "runtime-shared-library-path",
    "runtime-shared-libraries",
    "static-link-runtime-shared-libraries",
    "remove-unused-rsls",
    "use-network",
    "default-size",
    "default-background-color",
    "default-script-limits",
    "default-frame-rate",
    "frames.frame",
    "benchmark",
    "externs",
    "includes",
    "include-inheritance-dependencies-only",
    "include-resource-bundles",
    "resource-bundle-list",
    "keep-generated-actionscript",
    "compiler.library-path",
    "compiler.external-library-path",
    "compiler.source-path",
    "compiler.services",
    "compiler.namespaces.namespace",
    "compiler.mxml.compatibility-version",
    "compiler.mobile",
    "compiler.keep-as3-metadata",
    "compiler.theme",
    "compiler.preloader",
];

/// Rewrite Java single-dash long spellings in `args` to clap two-dash
/// spellings using the `mxmlc` [`JAVA_LONG_FLAGS`] table (the table is
/// consulted for bare names; dotted/dashed/multi-char names are longs
/// regardless, as in the original).
#[must_use]
/// Whether the raw argv already sets the `configname` token (any
/// spelling: `+configname[=v]`, `++configname`, `-configname`,
/// `--configname`), scanning stops at `--`. The AIR launchers
/// (`bin/amxmlc` = `mxmlc +configname=air "$@"`) rely on it: a
/// user-supplied configname later in argv wins over the injected
/// `+configname=air` (Java token buffer, last set wins), so the
/// port injects only when the user did not name one.
#[must_use]
pub fn has_configname_token(args: &[String]) -> bool {
    for arg in args {
        if arg == "--" {
            return false;
        }
        if !arg.starts_with('+') && !arg.starts_with('-') {
            continue;
        }
        let rest = arg.trim_start_matches(['+', '-']);
        let name = rest.split('=').next().unwrap_or(rest);
        if name == "configname" {
            return true;
        }
    }
    false
}

pub fn normalize_java_flags(args: &[String]) -> Vec<String> {
    normalize_with_flags(args, JAVA_LONG_FLAGS)
}

/// [`normalize_java_flags`] with a caller-supplied long-flag table
/// (the `compc` table differs: `directory`, `include-*`, `size-report`,
/// `compute-digest`, `verbose-stacktraces`, ...; compc passes it here).
#[must_use]
pub fn normalize_with_flags(args: &[String], long_flags: &[&str]) -> Vec<String> {
    args.iter()
        .map(|arg| {
            // `+flexlib=...` (append-style flexlib token): scalar token, so it
            // resolves exactly like `--flexlib=...`; the append flag only
            // matters for list re-expansion, which the single-pass resolver
            // never does (file-pass paths expand once, CLI paths verbatim).
            if let Some(rest) = arg.strip_prefix("+flexlib")
                && (rest.is_empty() || rest.starts_with('='))
            {
                return format!("--flexlib{rest}");
            }
            if let Some(rest) = arg.strip_prefix("+configname")
                && (rest.is_empty() || rest.starts_with('='))
            {
                return format!("--configname{rest}");
            }
            // Double-dash `+=` (`--flag+=v`): Java's parser accepts the
            // append spelling after either dash form
            // (`CommandLineConfigurator.java:145-152`); clap would hand
            // the value to the flag name, so rewrite to `--flag=v` like
            // the single-dash arm below. The append bit itself is
            // recovered from the raw argv by `scan_locale_occurrences`
            // (only `compiler.locale` consumes it today).
            if let Some(rest) = arg.strip_prefix("--")
                && let Some(eq) = rest.find('=')
                && rest[..eq].ends_with('+')
            {
                return format!("--{}={}", &rest[..eq - 1], &rest[eq + 1..]);
            }
            if let Some(rest) = arg.strip_prefix('-')
                && !rest.starts_with('-')
            {
                // `+=` is Java's append spelling: `--flag+=v` would hand
                // clap the value `+=v`, so rewrite to `--flag=v` and
                // match the base name (trailing `+`) against the table.
                let (name_part, value_part) = match rest.find('=') {
                    Some(eq) => (&rest[..eq], Some(&rest[eq + 1..])),
                    None => (rest, None),
                };
                let base = name_part.strip_suffix('+').unwrap_or(name_part);
                // Dotted names (`compiler.debug`) are always long flags;
                // single-char alphas are shorts (`-o`, `-l`).
                let is_long = base.contains('.')
                    || base.contains('-')
                    || long_flags.contains(&base)
                    || base.len() > 1;
                if is_long {
                    return match value_part {
                        Some(value) => {
                            let value = value.strip_prefix('+').unwrap_or(value);
                            format!("--{base}={value}")
                        }
                        None => format!("--{base}"),
                    };
                }
                // Short `-l+=v` append: strip the `+`s so clap sees
                // `-l=v` (single-char shorts never need the append
                // marker; layering appends repeatables anyway).
                if let Some(value) = value_part
                    && name_part.ends_with('+')
                {
                    let value = value.strip_prefix('+').unwrap_or(value);
                    return format!("-{base}={value}");
                }
            }
            arg.clone()
        })
        .collect()
}

/// List-valued config variables (`ConfigurationInfo` "infinite list");
/// space-separated spellings are rejected (`AmbiguousParse`).
/// Copied verbatim from `mxmlc-cli/src/cli/args.rs`.
pub const LIST_VARS: &[(&str, &str)] = &[
    ("locale", "compiler.locale"),
    ("compiler.locale", "compiler.locale"),
    ("source-path", "compiler.source-path"),
    ("compiler.source-path", "compiler.source-path"),
    ("library-path", "compiler.library-path"),
    ("compiler.library-path", "compiler.library-path"),
    ("external-library-path", "compiler.external-library-path"),
    (
        "compiler.external-library-path",
        "compiler.external-library-path",
    ),
    ("theme", "compiler.theme"),
    ("compiler.theme", "compiler.theme"),
    ("namespace", "compiler.namespaces.namespace"),
    (
        "compiler.namespaces.namespace",
        "compiler.namespaces.namespace",
    ),
    ("keep-as3-metadata", "compiler.keep-as3-metadata"),
    ("compiler.keep-as3-metadata", "compiler.keep-as3-metadata"),
    ("includes", "includes"),
    ("include-resource-bundles", "include-resource-bundles"),
    ("runtime-shared-library-path", "runtime-shared-library-path"),
];

/// Detect the `AmbiguousParse` case: list-valued option without `=`
/// followed by >1 token and no terminating option. Runs on the
/// normalized argv (two-dash spellings), as in `mxmlc-cli`.
#[must_use]
pub fn ambiguous_list_var(args: &[String]) -> Option<&'static str> {
    for (idx, arg) in args.iter().enumerate() {
        if arg == "--" {
            break;
        }
        let Some(name) = arg.strip_prefix("--") else {
            continue;
        };
        if name.contains('=') {
            continue;
        }
        let Some((_, canonical)) = LIST_VARS.iter().find(|(n, _)| *n == name) else {
            continue;
        };
        let first_value = idx + 1;
        if args.len().saturating_sub(first_value) <= 1 {
            continue;
        }
        // The reference scans from the second value onward; a later
        // option (or `--`) terminates the list and removes the ambiguity.
        if !args[first_value + 1..].iter().any(|a| a.starts_with('-')) {
            return Some(canonical);
        }
    }
    None
}

/// Java argument test (`CommandLineConfigurator.isAnArgument`,
/// `CommandLineConfigurator.java:331` in the SDK tree): a token
/// starting with `-` whose second char is not a digit.
fn is_java_argument(token: &str) -> bool {
    token.len() > 1
        && token.starts_with('-')
        && !token[1..].starts_with(|c: char| c.is_ascii_digit())
}

/// Split one occurrence's comma list (trimmed, blanks dropped), the
/// per-occurrence form of [`split_multi`].
fn split_locale_value(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|piece| !piece.is_empty())
        .map(ToString::to_string)
        .collect()
}

/// Recover the `compiler.locale` occurrences from raw (pre-normalize)
/// Java argv, in argv order with `+=` append flags intact — the
/// information clap parsing loses (`normalize` strips `+=`, and the
/// two spellings land in separate fields in `mxmlc`).
///
/// Mirrors `CommandLineConfigurator.parse`
/// (`CommandLineConfigurator.java:53-320`): `-locale` is the leaf
/// alias of `compiler.locale` (`getAliases` at `:339`); `+=`
/// marks append (`:145-152`); space form consumes following
/// non-argument tokens (here exactly one, matching both CLIs' clap
/// surfaces — Java accumulates more, see the FLEX-163 doc entry);
/// `--` ends option processing; `+token` forms consume their value.
/// Empty values (bare flag, `-locale=`) yield empty occurrences,
/// which the locale fold treats as the Java clear/reset case.
#[must_use]
pub fn scan_locale_occurrences(args: &[String]) -> Vec<crate::LocaleOccurrence> {
    use crate::LocaleOccurrence;
    let mut occurrences = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            break;
        }
        if arg.starts_with('+') {
            // `+token` / `++token`: `=` form stands alone, space form
            // consumes the next token as the token value.
            if !arg.contains('=') {
                i += 1;
            }
            i += 1;
            continue;
        }
        if !is_java_argument(arg) {
            i += 1;
            continue;
        }
        // One or two dashes (`CommandLineConfigurator.java:144`).
        let body = arg.strip_prefix('-').unwrap_or(arg);
        let body = body.strip_prefix('-').unwrap_or(body);
        let (name, append, value) = if let Some(plus) = body.find("+=") {
            (&body[..plus], true, Some(&body[plus + 2..]))
        } else if let Some(eq) = body.find('=') {
            (&body[..eq], false, Some(&body[eq + 1..]))
        } else {
            (body, false, None)
        };
        if name != "locale" && name != "compiler.locale" {
            i += 1;
            continue;
        }
        match value {
            Some(value) => occurrences.push(LocaleOccurrence {
                append,
                values: split_locale_value(value),
            }),
            None => match args.get(i + 1) {
                Some(next) if !is_java_argument(next) => {
                    occurrences.push(LocaleOccurrence {
                        append,
                        values: split_locale_value(next),
                    });
                    i += 1;
                }
                _ => occurrences.push(LocaleOccurrence {
                    append,
                    values: Vec::new(),
                }),
            },
        }
        i += 1;
    }
    occurrences
}

/// Split repeatable comma-separated multi-value args (`-source-path=foo,bar`
/// plus `-source-path baz`): `None` when the flag was never given (layer
/// falls through to the config), `Some` (possibly empty, as in Java
/// `-locale=`) otherwise. Copied from `mxmlc-cli/src/cli/args.rs`.
#[must_use]
pub fn split_multi(values: &[String]) -> Option<Vec<String>> {
    if values.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for value in values {
        for piece in value.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() {
                out.push(piece.to_string());
            }
        }
    }
    Some(out)
}
