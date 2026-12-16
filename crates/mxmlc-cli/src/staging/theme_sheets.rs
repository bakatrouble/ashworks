//! Theme stylesheet harvest for the PreLink `_Styles` body
//! (`CompilerSwcContext.getThemeStyleSheets` →
//! `StylesContainer.loadDefaultStyles`).

use std::path::{Path, PathBuf};

/// Theme stylesheet texts `(origin, css)` for the PreLink styles body:
/// Java `CompilerSwcContext.load` collects each `.css` theme file itself
/// and every `.css` entry of a theme SWC into `themeStyles`
/// (`CompilerSwcContext.java:120-139`), fed to
/// `StylesContainer.loadDefaultStyles` after the SWC defaults. The
/// Flex 3 swap (`CompilerConfiguration.getThemeFiles:2097-2116`) replaces
/// a sole `themes/Spark/spark.css` theme with `themes/Halo/halo.swc` at
/// compatibility <= 3.0.
#[must_use]
pub fn theme_sheet_texts(
    theme_files: &[PathBuf],
    compatibility_version: Option<&str>,
) -> Vec<(String, String)> {
    let files = flex3_theme_swap(theme_files, compatibility_version);
    let mut sheets = Vec::new();
    for path in &files {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if ext == "css" {
            if let Ok(text) = std::fs::read_to_string(path) {
                sheets.push((path.display().to_string(), text));
            }
        } else if ext == "swc"
            && let Ok(archive) = flex_swc::SwcArchive::open(path)
        {
            let mut names: Vec<&String> = archive
                .entries
                .keys()
                .filter(|name| {
                    Path::new(name.as_str())
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("css"))
                })
                .collect();
            names.sort();
            for name in names {
                let text = String::from_utf8_lossy(&archive.entries[name]).into_owned();
                sheets.push((format!("{}${name}", path.display()), text));
            }
        }
    }
    sheets
}

/// Java `getThemeFiles` Flex 3 swap: a sole Spark `.css` theme becomes
/// the Halo SWC at compatibility <= 3.0 (major.minor <= 3.0).
fn flex3_theme_swap(theme_files: &[PathBuf], compatibility_version: Option<&str>) -> Vec<PathBuf> {
    let Some(version) = compatibility_version else {
        return theme_files.to_vec();
    };
    let mut parts = version.split('.');
    let major: u32 = parts
        .next()
        .and_then(|p| p.parse().ok())
        .unwrap_or(u32::MAX);
    let minor: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let suffix = "/themes/Spark/spark.css";
    if theme_files.len() != 1 || (major, minor) > (3, 0) {
        return theme_files.to_vec();
    }
    let only = theme_files[0].display().to_string();
    only.strip_suffix(suffix).map_or_else(
        || theme_files.to_vec(),
        |prefix| vec![PathBuf::from(format!("{prefix}/themes/Halo/halo.swc"))],
    )
}
