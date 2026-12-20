//! Ordering rules for the `_Styles` body (sheet parse order and
//! per-subject block buckets).
//!
//! Sheet order: SWC `defaults.css` sheets before `.css` theme
//! sheets (the grouping is cascade-significant: theme sheets parse
//! after SWC defaults in `StylesContainer.loadDefaultStyles`,
//! `StylesContainer.java:783-822`), input (unit-encounter) order
//! within each group. The reference collected SWC defaults into a
//! `HashSet<VirtualFile>` (`PreLink.locateStyleDefaults`,
//! `flex2/tools/PreLink.java:307-347`) and prepended that set's
//! bucket walk; that tiebreak was incidental ordering only, so
//! input order replaces it. Duplicate origins keep every index, in
//! input order, exactly as the reference keyed expansion did.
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

/// Sheet indices in parse order: SWC sheets first, then `.css`
/// theme sheets, each group in input order (the caller's
/// unit-encounter order). The SWC-before-theme grouping is
/// cascade-significant; the order within a group is our
/// deterministic encounter order.
pub(super) fn sheet_parse_order(origins: &[String]) -> Vec<usize> {
    let is_css = |origin: &str| origin.to_ascii_lowercase().ends_with(".css");
    let mut out: Vec<usize> = origins
        .iter()
        .enumerate()
        .filter(|(_, origin)| !is_css(origin))
        .map(|(i, _)| i)
        .collect();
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
