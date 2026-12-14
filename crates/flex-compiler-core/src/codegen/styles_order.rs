//! Java ordering rules for the `_Styles` body (sheet parse order and
//! per-subject block buckets).
//!
//! Sheet order: `PreLink.locateStyleDefaults`
//! (`flex2/tools/PreLink.java:307-347`) collects every compiled unit's
//! SWC `defaults.css` file into a plain `HashSet<VirtualFile>` and
//! `CompilerConfiguration.addDefaultsCssFiles`
//! (`CompilerConfiguration.java:2212-2218`) prepends that set's
//! iteration order to the defaults list, which
//! `StylesContainer.loadDefaultStyles` (`StylesContainer.java:783-822`)
//! then parses in order (theme sheets last, in list order). A SWC
//! defaults file's `VirtualFile` name is `<swc path>$defaults.css`
//! (`SwcLazyReadArchive.java:74-75`, `SwcDirectoryArchive.java:116,133`)
//! and its `hashCode` is that name's `String.hashCode`
//! (`VirtualZipFile.java:199-202`, `LocalFile.java:184-186`), so the
//! parse order is the JDK `HashMap` bucket walk over those names with
//! insertion order (unit order) breaking bucket ties — simulated by
//! [`flex_media::hashmap_iteration_order`].
//!
//! Block order (Flex 4 advanced): StyleDefs live in a
//! `LinkedHashMap<String, StyleDef>` keyed by subject
//! (`StyleModule.java:75,85`); `StylesContainer.processDependencies`
//! (`StylesContainer.java:204-220`) filters that map in iteration
//! (insertion) order into the template list, and `StyleDef.vm:76,95`
//! emits each StyleDef's declarations in its `LinkedHashMap` order
//! keyed by selector string (`StyleDef.java:160-171`). The subject is
//! the right-most compound's type (`StyleModule.java:575-702`); a
//! right-most universal/class/id/pseudo compound yields subject `*`,
//! which `StylesContainer.addAdvancedSelectorToStyleDef` rekeys to
//! `global` (`StylesContainer.java:542-551`), sharing the `global`
//! bucket with the bare `global` selector.

use flex_css::selector::SelectorAst;

/// Sheet indices in Java parse order: SWC sheets by the
/// `HashSet<VirtualFile>` bucket walk over `<origin>$defaults.css`
/// names (insertion order = input order, the caller's unit-encounter
/// order), then `.css` theme sheets in input order
/// (`StylesContainer.loadDefaultStyles` parses themes after the SWC
/// defaults).
pub(super) fn sheet_parse_order(origins: &[String]) -> Vec<usize> {
    let is_css = |origin: &str| origin.to_ascii_lowercase().ends_with(".css");
    let mut keys: Vec<String> = Vec::new();
    for origin in origins.iter().filter(|origin| !is_css(origin)) {
        let key = format!("{origin}$defaults.css");
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    let ranked: Vec<&str> = flex_media::hashmap_iteration_order(&keys)
        .into_iter()
        .map(|i| keys[i].as_str())
        .collect();
    let mut out: Vec<usize> = Vec::with_capacity(origins.len());
    for key in ranked {
        for (i, origin) in origins.iter().enumerate() {
            if !is_css(origin) && format!("{origin}$defaults.css") == key && !out.contains(&i) {
                out.push(i);
            }
        }
    }
    out.extend(
        origins
            .iter()
            .enumerate()
            .filter(|(_, origin)| is_css(origin))
            .map(|(i, _)| i),
    );
    out
}

/// Java advanced StyleDef bucket key of a selector: the right-most
/// compound's type name, or `global` when it has none.
pub(super) fn bucket_key(ast: &SelectorAst) -> String {
    ast.parts
        .last()
        .and_then(|part| part.type_name.as_deref())
        .unwrap_or("global")
        .to_string()
}
