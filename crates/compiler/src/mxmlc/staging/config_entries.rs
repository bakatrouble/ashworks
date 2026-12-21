//! Layered config `<external-library-path>` / `<include-libraries>` scans
//! split from `swc_inputs.rs` (layout cap). Tokens resolved here feed the
//! reference `Configuration.getAllExcludedLibraries` / include group.

/// Config `<compiler><include-libraries>` entries (shared
/// quick-xml section scan, like [`config_external_entries`]).
#[must_use]
pub(crate) fn config_include_entries(config_texts: &[String], flexlib: &str) -> Vec<String> {
    let mut out = Vec::new();
    for text in config_texts {
        let stripped = super::config::strip_xml_comments(text);
        for block in ash_config::xml_scan::section_blocks(&stripped, "include-libraries") {
            for entry in super::config::tag_values(&stripped[block.body], "path-element") {
                out.push(entry.replace("${flexlib}", flexlib));
            }
        }
    }
    out
}

/// Expand the runtime/player tokens of one path entry, in Java's
/// `expandTokens` order (`CompilerConfiguration.java:130-141`):
/// `{playerglobalHome}` / `{airHome}` from the resolved runtime homes
/// (`env.properties` > env var; see [`super::env::runtime_homes`]),
/// then `{targetPlayerMajorVersion}` / `{targetPlayerMinorVersion}`.
/// `${flexlib}` expansion is left to the callers that already do it.
#[must_use]
pub(crate) fn expand_runtime_player_tokens(
    entry: &str,
    player: &str,
    homes: &super::env::RuntimeHomes,
) -> String {
    let (major, minor) = player.split_once('.').unwrap_or((player, "0"));
    entry
        .replace("{playerglobalHome}", &homes.playerglobal)
        .replace("{airHome}", &homes.air)
        .replace("{targetPlayerMajorVersion}", major)
        .replace("{targetPlayerMinorVersion}", minor)
}

/// Config `<compiler><external-library-path>` entries (shared
/// quick-xml section scan, like `<externs>`). Expands `${flexlib}`, the runtime homes
/// (`{playerglobalHome}` / `{airHome}`) and the target player's
/// `{targetPlayerMajorVersion}` / `{targetPlayerMinorVersion}`.
#[must_use]
pub fn config_external_entries(
    config_texts: &[String],
    flexlib: &str,
    player: &str,
) -> Vec<String> {
    let homes = super::env::runtime_homes(flexlib);
    config_external_entries_with_homes(config_texts, flexlib, player, &homes)
}

/// [`config_external_entries`] over pre-resolved runtime homes (the
/// pure core the commit check and tests share).
#[must_use]
pub(crate) fn config_external_entries_with_homes(
    config_texts: &[String],
    flexlib: &str,
    player: &str,
    homes: &super::env::RuntimeHomes,
) -> Vec<String> {
    let mut out = Vec::new();
    for text in config_texts {
        let stripped = super::config::strip_xml_comments(text);
        for block in ash_config::xml_scan::section_blocks(&stripped, "external-library-path") {
            for entry in super::config::tag_values(&stripped[block.body], "path-element") {
                out.push(
                    expand_runtime_player_tokens(&entry, player, homes)
                        .replace("${flexlib}", flexlib),
                );
            }
        }
    }
    out
}

/// Whether the layered config/CLI declares any external-library path
/// (`Configuration.getAllExcludedLibraries`). Used to distinguish a
/// hermetic run with no declarations (baked-in fallback) from a config
/// that deliberately supplies its own globals.
#[must_use]
pub(crate) fn has_config_external_library_declaration(
    config_texts: &[String],
    flexlib: &str,
    player: &str,
) -> bool {
    !config_external_entries(config_texts, flexlib, player).is_empty()
}
