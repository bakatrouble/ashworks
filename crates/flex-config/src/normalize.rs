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
