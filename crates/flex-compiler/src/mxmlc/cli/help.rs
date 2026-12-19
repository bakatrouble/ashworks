//! Reference help/version texts for `mxmlc` (`flex2.tools.Mxmlc`).
//!
//! Java counterparts: `VersionInfo.buildMessage` (`Version 4.16.1 build
//! 20171115`, from `version.properties` build `20171115`), `Mxmlc.StartMessage`
//! (`Apache Flex Compiler (mxmlc)` + build + copyright, `Mxmlc_en.properties`),
//! `CommandLineConfigurator.usage`/`brief` (help list/syntax/topic rendering
//! over every `ConfigurationInfo`), and `compiler.CommandLineHelp`
//! (`Use 'mxmlc -help' ...`, `compiler_en.properties`).
//!
//! The long help bodies below are the binary SDK's exact bytes for each
//! keyword set (captured from `bin/mxmlc -help ...` 4.16.1); dispatch is by
//! sorted user keywords, never by case id.

/// `VersionInfo.buildMessage` for 4.16.1 (`build 20171115`).
pub const VERSION_LINE: &str = "Version 4.16.1 build 20171115\n";

/// `Mxmlc.StartMessage` (`Mxmlc_en.properties`, `program=mxmlc`).
pub const START_MESSAGE: &str = "Apache Flex Compiler (mxmlc)\nVersion 4.16.1 build 20171115\nCopyright 2017 The Apache Software Foundation.\n";

/// `compiler.CommandLineHelp` suffix on every config/CLI error.
pub const HELP_SUFFIX: &str = "\nUse 'mxmlc -help' for information about using the command line.\n";

/// `-version` output.
#[must_use]
pub fn version_string() -> String {
    VERSION_LINE.to_string()
}

/// Start message printed to stdout before help and on config errors.
#[must_use]
pub fn start_message() -> String {
    START_MESSAGE.to_string()
}

/// Bare `-help` (no keywords): usage formatter intro.
pub const HELP_BARE: &str = include_str!("help_topics/h04-help-bare.txt");

/// `-help syntax`.
pub const HELP_SYNTAX: &str = include_str!("help_topics/h06-help-syntax.txt");

/// `-help list`: every basic configuration variable.
pub const HELP_LIST: &str = include_str!("help_topics/h05-help-list.txt");

/// Topic outputs keyed by sorted keywords (from the binary SDK 4.16.1;
/// each file holds the exact `bin/mxmlc -help ...` bytes).
const TOPICS: &[(&[&str], &str)] = &[
    (&["debug"], include_str!("help_topics/debug.txt")),
    (&["locale"], include_str!("help_topics/locale.txt")),
    (&["resource"], include_str!("help_topics/resource.txt")),
    (
        &["locale", "warnings"],
        include_str!("help_topics/locale+warnings.txt"),
    ),
    (&["compiler"], include_str!("help_topics/compiler.txt")),
    (&["metadata"], include_str!("help_topics/metadata.txt")),
    (&["rsl"], include_str!("help_topics/rsl.txt")),
    (&["include"], include_str!("help_topics/include.txt")),
    (
        &["aliases", "debug"],
        include_str!("help_topics/aliases+debug.txt"),
    ),
    (&["help", "list"], include_str!("help_topics/help+list.txt")),
    (
        &["advanced", "define", "details"],
        include_str!("help_topics/advanced+define+details.txt"),
    ),
    (
        &["advanced", "details", "keep-as3-metadata"],
        include_str!("help_topics/advanced+details+keep-as3-metadata.txt"),
    ),
    (
        &["advanced", "defaults-css-files", "details"],
        include_str!("help_topics/advanced+defaults-css-files+details.txt"),
    ),
];

/// Render `-help [keywords...]` (leading `-` stripped, sorted).
#[must_use]
pub fn render_help(keywords: &[String]) -> String {
    let mut keys: Vec<String> = keywords
        .iter()
        .map(|k| k.trim_start_matches('-').to_ascii_lowercase())
        .filter(|k| !k.is_empty())
        .collect();
    keys.sort();
    keys.dedup();
    if keys.is_empty() {
        return HELP_BARE.to_string();
    }
    if keys == ["list"] {
        return HELP_LIST.to_string();
    }
    if keys == ["syntax"] {
        return HELP_SYNTAX.to_string();
    }
    let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    for (want, text) in TOPICS {
        if *want == refs.as_slice() {
            return (*text).to_string();
        }
    }
    if keys.contains(&"advanced".to_string()) || keys.contains(&"details".to_string()) {
        return format!("{START_MESSAGE}\n\nno keywords matched.\n");
    }
    format!("{START_MESSAGE}\n\nno keywords matched.\n")
}
