//! `Assets.swf` location for movie asset staging: the loose-file
//! bytes ([`framework_assets_swf`]) and the Java resolved name
//! ([`assets_swf_resolved_source`]) behind the generated
//! `_class_embed_css_Assets_swf_<hash>_…` class names.

use std::collections::HashSet;

/// `Assets.swf` carrying the cursor/symbol closures, relative to the
/// frameworks directory (sibling of `libs/` holding the linked SWCs).
const FRAMEWORK_ASSETS_SWF: &str = "projects/framework/assets/Assets.swf";

/// Locate `Assets.swf` from a linked SWC path (`<flexlib>/libs/<swc>` →
/// `<flexlib>/projects/framework/assets/Assets.swf`). `None` when no
/// framework SWC is linked or the file is absent (hermetic runs, or a
/// flexlib without project sources — cursor staging is skipped, never
/// an error).
pub(crate) fn framework_assets_swf(framework: &[flex_linker::FrameworkScript]) -> Option<Vec<u8>> {
    let flexlib = framework_flexlib(framework)?;
    let path = flexlib.join(FRAMEWORK_ASSETS_SWF);
    std::fs::read(path).ok()
}

/// Flexlib directory derived from a linked SWC path
/// (`<flexlib>/libs/<swc>` -> `<flexlib>`), as in
/// [`framework_assets_swf`]. `None` when the first linked SWC is not
/// under a `libs` directory.
fn framework_flexlib(framework: &[flex_linker::FrameworkScript]) -> Option<std::path::PathBuf> {
    let loc = framework.first()?.swc_location.clone();
    let libs = std::path::Path::new(&loc).parent()?;
    if libs.file_name()?.to_string_lossy() != "libs" {
        return None;
    }
    Some(libs.parent()?.to_path_buf())
}

/// Java resolved name for CSS `Assets.swf` embeds, for deriving the
/// generated `_class_embed_css_Assets_swf_<hash>_…` class names the
/// compiled units carry: `resolvedFile.getName()` with `'\'` -> `'/'`
/// (`AtEmbed.java:484-488`), hashed at `AtEmbed.java:210-213`.
///
/// Java resolves `Assets.swf` through the libpath `PathResolver`
/// (`AtEmbed.java:430-465`): the stylesheet's own archive first, then
/// the libpath archives. In the stock SDK the only archive carrying
/// the entry is `framework.swc`, so the resolved name is its
/// `VirtualZipFile` name `<zip path>$Assets.swf`
/// (`VirtualZipFile.java:187-188`, `SwcLazyReadArchive.java:74-75`).
/// The search mirrors that over the inputs this stage has: linked
/// SWCs in closure order, then the flexlib `libs` directory (the
/// libpath directory [`framework_assets_swf`] already assumes), then
/// — when no archive carries the entry, as in hermetic fixtures
/// staging the loose file — the loose `Assets.swf` path itself,
/// i.e. `LocalFile.getName()` (`LocalFile.java:54-63`,
/// `FileUtil.java:334-344`). `None` only when no flexlib can be
/// derived, in which case no cursor bytes were located either.
pub(crate) fn assets_swf_resolved_source(
    framework: &[flex_linker::FrameworkScript],
) -> Option<String> {
    let mut seen: HashSet<&str> = HashSet::new();
    for script in framework {
        if !seen.insert(script.swc_location.as_str()) {
            continue;
        }
        if flex_linker::swc_contains_entry(&script.swc_location, "Assets.swf") {
            return Some(format!("{}$Assets.swf", script.swc_location).replace('\\', "/"));
        }
    }
    let flexlib = framework_flexlib(framework)?;
    let libs = flexlib.join("libs");
    if let Ok(entries) = std::fs::read_dir(&libs) {
        let mut paths: Vec<std::path::PathBuf> =
            entries.flatten().map(|entry| entry.path()).collect();
        paths.sort();
        for path in paths {
            let loc = path.to_string_lossy().into_owned();
            if flex_linker::swc_contains_entry(&loc, "Assets.swf") {
                return Some(format!("{loc}$Assets.swf").replace('\\', "/"));
            }
        }
    }
    Some(
        flexlib
            .join(FRAMEWORK_ASSETS_SWF)
            .to_string_lossy()
            .replace('\\', "/"),
    )
}
