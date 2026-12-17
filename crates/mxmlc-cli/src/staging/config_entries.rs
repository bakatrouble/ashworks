//! Layered config `<external-library-path>` / `<include-libraries>` scans
//! split from `swc_inputs.rs` (layout cap). Tokens resolved here feed the
//! reference `Configuration.getAllExcludedLibraries` / include group.

/// Config `<compiler><include-libraries>` entries (hand-rolled scan,
/// like [`config_external_entries`]).
#[must_use]
pub(crate) fn config_include_entries(config_texts: &[String], flexlib: &str) -> Vec<String> {
    let mut out = Vec::new();
    for text in config_texts {
        let stripped = super::config::strip_xml_comments(text);
        let mut rest = stripped.as_str();
        while let Some(at) = rest.find("<include-libraries") {
            let body_start = at + "<include-libraries".len();
            let Some(end) = rest[body_start..].find("</include-libraries>") else {
                break;
            };
            let body = &rest[body_start..body_start + end];
            for entry in super::config::tag_values(body, "path-element") {
                out.push(entry.replace("${flexlib}", flexlib));
            }
            rest = &rest[body_start + end + "</include-libraries>".len()..];
        }
    }
    out
}

/// Config `<compiler><external-library-path>` entries (hand-rolled scan,
/// like `<externs>`). Expands `${flexlib}`, `{playerglobalHome}` (the
/// flexlib `libs/player` tree) and the target player's
/// `{targetPlayerMajorVersion}` / `{targetPlayerMinorVersion}`.
#[must_use]
pub fn config_external_entries(
    config_texts: &[String],
    flexlib: &str,
    player: &str,
) -> Vec<String> {
    let (major, minor) = player.split_once('.').unwrap_or((player, "0"));
    let player_home = format!("{flexlib}/libs/player");
    let mut out = Vec::new();
    for text in config_texts {
        let stripped = super::config::strip_xml_comments(text);
        let mut rest = stripped.as_str();
        while let Some(at) = rest.find("<external-library-path") {
            let body_start = at + "<external-library-path".len();
            let Some(end) = rest[body_start..].find("</external-library-path>") else {
                break;
            };
            let body = &rest[body_start..body_start + end];
            for entry in super::config::tag_values(body, "path-element") {
                out.push(
                    entry
                        .replace("${flexlib}", flexlib)
                        .replace("{playerglobalHome}", &player_home)
                        .replace("{targetPlayerMajorVersion}", major)
                        .replace("{targetPlayerMinorVersion}", minor),
                );
            }
            rest = &rest[body_start + end + "</external-library-path>".len()..];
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
