//! IR construction from `parse_stylesheet` + `group_by_subject` output.

use std::collections::HashMap;

use crate::group_by_subject;
use crate::model::{CssValue, Rule, StyleSheet};
use crate::selector::SelectorAst;

use super::ir::{AdvancedDeclIr, DeclBlockIr, SelectorNodeIr, StyleDefIr, StylePropIr, dehyphenize};
use super::media_list::escape_media_list;

/// Build one [`StyleDefIr`] per subject bucket from a parsed sheet.
///
/// Grouping comes from [`group_by_subject`]; selector ASTs are looked up from
/// the sheet by raw selector text (no re-parse). With `advanced == false`
/// (Flex 3 path) `@media` entries and selectors with id/pseudo/descendant
/// conditions are skipped, mirroring `StyleModule.extractStyles` +
/// `addSelectorToStyleDef` (legacy keeps one def per type or per single
/// class; `Type.class` files under its class name, bare `*` under `global`).
#[must_use]
pub fn build_style_defs(sheet: &StyleSheet, advanced: bool) -> Vec<StyleDefIr> {
    let mut asts: HashMap<&str, &SelectorAst> = HashMap::new();
    for rule in &sheet.rules {
        match rule {
            Rule::Style(style) => {
                for selector in &style.selectors {
                    asts.entry(selector.raw.as_str()).or_insert(&selector.ast);
                }
            }
            Rule::Media(media) => {
                for style in &media.rules {
                    for selector in &style.selectors {
                        asts.entry(selector.raw.as_str()).or_insert(&selector.ast);
                    }
                }
            }
            Rule::FontFace(_) | Rule::Import(_) | Rule::IgnoredAtRule { .. } => {}
        }
    }

    if advanced {
        build_advanced(&asts, sheet)
    } else {
        build_legacy(&asts, sheet)
    }
}

fn build_advanced(asts: &HashMap<&str, &SelectorAst>, sheet: &StyleSheet) -> Vec<StyleDefIr> {
    // Java bucketing (`StyleModule.addAdvancedSelectorToStyleDef`,
    // StyleModule.java:535-560): the bucket key is the rightmost
    // selector value with `"*"` folded to `"global"`, while the
    // `StyleDef` subject keeps the first-seen value (`"*"` for
    // class/id/pseudo/universal selectors, `"global"` only when a
    // `global` selector created the bucket). `StyleModule.vm:275-279`
    // gates the `stylesRoot` reset on that subject.
    struct Row<'a> {
        key: String,
        value: String,
        entry: crate::SubjectEntry<'a>,
    }
    let mut rows: Vec<Row<'_>> = Vec::new();
    for group in group_by_subject(sheet) {
        for entry in group.entries {
            let Some(ast) = asts.get(entry.selector) else {
                continue;
            };
            let value = ast
                .parts
                .last()
                .and_then(|part| part.type_name.clone())
                .unwrap_or_else(|| "*".to_string());
            let key = if value == "*" {
                "global".to_string()
            } else {
                value.clone()
            };
            rows.push(Row { key, value, entry });
        }
    }
    rows.sort_by_key(|row| row.entry.index);
    let mut defs: Vec<StyleDefIr> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for row in rows {
        let bucket = match keys.iter().position(|key| *key == row.key) {
            Some(index) => index,
            None => {
                keys.push(row.key);
                defs.push(StyleDefIr {
                    subject: row.value,
                    is_type_selector: false,
                    advanced: true,
                    declarations: Vec::new(),
                    styles: Vec::new(),
                    effect_styles: Vec::new(),
                });
                defs.len() - 1
            }
        };
        let entry = &row.entry;
        // Merge entries sharing (selector, media) into one declaration with
        // several blocks, mirroring `addAdvancedDeclaration`'s
        // `getDeclarationBlock(selector, mediaList)` merge.
        let declarations = &mut defs[bucket].declarations;
        {
            let Some(ast) = asts.get(entry.selector) else {
                continue;
            };
            let media = entry.media.map(escape_media_list);
            let selector_text = selector_string(ast);
            // Find or create the declaration for this selector text; blocks
            // with different media lists stay separate.
            let index = if let Some(index) = declarations
                .iter()
                .position(|decl| decl.selector_text == selector_text)
            {
                index
            } else {
                declarations.push(AdvancedDeclIr {
                    selector_text: selector_text.clone(),
                    chain: chain_from_ast(ast),
                    blocks: Vec::new(),
                });
                declarations.len() - 1
            };
            // Java `StyleDeclaration.getDeclarationBlock`
            // (StyleDeclaration.java:207-232): a non-null media list
            // always creates a new block; only null-media blocks
            // merge into the cached block for the selector.
            let block_index = match &media {
                Some(_) => None,
                None => declarations[index]
                    .blocks
                    .iter()
                    .position(|block| block.media.is_none()),
            };
            let block_index = if let Some(block_index) = block_index {
                block_index
            } else {
                declarations[index].blocks.push(DeclBlockIr {
                    media: media.clone(),
                    ..DeclBlockIr::default()
                });
                declarations[index].blocks.len() - 1
            };
            let block = &mut declarations[index].blocks[block_index];
            for declaration in entry.declarations {
                push_prop(
                    block,
                    declaration.name.as_str(),
                    &declaration.value,
                    declaration.line,
                );
            }
            // Java `StyleDef.addAdvancedDeclaration`
            // (StyleDef.java:189-210): a null-media declaration clobbers
            // same-named properties in every other existing block of
            // this selector, so later blocks win in earlier ones too.
            if media.is_none() {
                let updates: Vec<(String, String, u32)> = declarations[index].blocks[block_index]
                    .props
                    .iter()
                    .map(|prop| (prop.name.clone(), prop.value.clone(), prop.line))
                    .collect();
                for (other_pos, other) in declarations[index].blocks.iter_mut().enumerate() {
                    if other_pos == block_index {
                        continue;
                    }
                    for (name, value, line) in &updates {
                        if let Some(prop) = other.props.iter_mut().find(|p| &p.name == name) {
                            prop.value = value.clone();
                            prop.line = *line;
                        }
                    }
                }
            }
        }
    }
    defs
}

fn build_legacy(asts: &HashMap<&str, &SelectorAst>, sheet: &StyleSheet) -> Vec<StyleDefIr> {
    // (subject, is_type_selector) buckets in first-seen order.
    let mut defs: Vec<StyleDefIr> = Vec::new();
    for group in group_by_subject(sheet) {
        for entry in group.entries {
            // Flex 3 ignores `@media` entirely (`addMediaRule` is gated on
            // `advanced`).
            if entry.media.is_some() {
                continue;
            }
            let Some(ast) = asts.get(entry.selector) else {
                continue;
            };
            let Some((subject, is_type)) = legacy_subject(ast) else {
                continue;
            };
            let index = if let Some(index) = defs
                .iter()
                .position(|def| def.subject == subject && def.is_type_selector == is_type)
            {
                index
            } else {
                defs.push(StyleDefIr {
                    subject: subject.clone(),
                    is_type_selector: is_type,
                    advanced: false,
                    declarations: Vec::new(),
                    styles: Vec::new(),
                    effect_styles: Vec::new(),
                });
                defs.len() - 1
            };
            let def = &mut defs[index];
            for declaration in entry.declarations {
                let name = dehyphenize(&declaration.name);
                // Legacy props print authored values verbatim except
                // ClassReference/embed resolution (bare class / var).
                let value = match &declaration.value {
                    CssValue::Function { name: fname, .. }
                        if fname == "ClassReference" || fname == "Embed" =>
                    {
                        render_value(&declaration.value)
                    }
                    other => other.to_flex_string(),
                };
                // Java `processPropertyDescriptor` (StyleDef.java:566-569)
                // appends effect styles per declaration occurrence, no dedup.
                if name.ends_with("Effect") {
                    def.effect_styles.push(name.clone());
                }
                match def.styles.iter_mut().find(|prop| prop.name == name) {
                    Some(prop) => {
                        prop.value = value;
                        prop.line = declaration.line;
                    }
                    None => def.styles.push(StylePropIr {
                        name,
                        value,
                        line: declaration.line,
                    }),
                }
            }
        }
    }
    defs
}

/// Flex 3 subject classification: single compound, no id/pseudo/descendant.
/// Returns `(subject, is_type_selector)`.
fn legacy_subject(ast: &SelectorAst) -> Option<(String, bool)> {
    let [part] = ast.parts.as_slice() else {
        return None;
    };
    if part.id.is_some() || !part.pseudo_classes.is_empty() || part.classes.len() > 1 {
        return None;
    }
    if let Some(class) = part.classes.first() {
        return Some((class.clone(), false));
    }
    if let Some(type_name) = &part.type_name {
        // Legacy subjects are unqualified (local name only):
        // `qualifiedTypeSelectors=false` merges same-named types
        // across packages into one StyleDef.
        let local = type_name.rsplit('.').next().unwrap_or(type_name.as_str());
        return Some((local.to_string(), true));
    }
    if part.universal {
        return Some(("global".to_string(), false));
    }
    None
}

fn chain_from_ast(ast: &SelectorAst) -> Vec<SelectorNodeIr> {
    ast.parts
        .iter()
        .map(|part| {
            let has_conditions =
                !part.classes.is_empty() || part.id.is_some() || !part.pseudo_classes.is_empty();
            let value = match &part.type_name {
                Some(type_name) => type_name.clone(),
                None if part.universal && !has_conditions => "*".to_string(),
                None => String::new(),
            };
            let mut conditions = Vec::new();
            for class in &part.classes {
                conditions.push(("class".to_string(), class.clone()));
            }
            if let Some(id) = &part.id {
                conditions.push(("id".to_string(), id.clone()));
            }
            for pseudo in &part.pseudo_classes {
                conditions.push(("pseudo".to_string(), pseudo.clone()));
            }
            SelectorNodeIr { value, conditions }
        })
        .collect()
}

/// `StyleSelector.toString`: ancestor chain joined by spaces, each node its
/// value plus `.class` / `#id` / `:pseudo` conditions.
fn selector_string(ast: &SelectorAst) -> String {
    use std::fmt::Write as _;
    chain_from_ast(ast)
        .iter()
        .map(|node| {
            let mut text = node.value.clone();
            for (kind, value) in &node.conditions {
                match kind.as_str() {
                    "class" => {
                        let _ = write!(text, ".{value}");
                    }
                    "id" => {
                        let _ = write!(text, "#{value}");
                    }
                    _ => {
                        let _ = write!(text, ":{value}");
                    }
                }
            }
            text
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// AS3 expression for one declaration value. `ClassReference(path)` is the
/// bare class (`mx.core.UITextField`, `null` for `ClassReference(null)`), as
/// `StyleDef.vm` prints it; everything else is the `StyleProperty` string.
fn render_value(value: &CssValue) -> String {
    if let CssValue::Function { name, args } = value
        && name == "ClassReference"
    {
        let path = args
            .first()
            .map_or_else(String::new, |arg| arg.trim().trim_matches('"').to_string());
        return if path.is_empty() || path == "null" {
            "null".to_string()
        } else {
            path
        };
    }
    // Compiler-resolved embeds (`_resolvedSource` arg present) print as
    // the mangled embed var `StyleDef.vm` declares; unresolved embeds
    // keep the inline `Embed(…)` expression.
    if let CssValue::Function { name, args } = value
        && name == "Embed"
        && let Some(var) = embed_var_name(args)
    {
        return var;
    }
    match value {
        // The reference prints colors as lowercase `0xrrggbb`, list items too.
        CssValue::Color(text) => text.to_lowercase(),
        CssValue::List(items) => {
            let inner: Vec<String> = items.iter().map(render_value).collect();
            format!("[{}]", inner.join(", "))
        }
        other => other.to_flex_string(),
    }
}

/// Mangled embed var name for a compiler-resolved `Embed(…)` value
/// (`_resolvedSource` arg present), else `None`.
fn embed_var_name(args: &[String]) -> Option<String> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    let mut positional = 0usize;
    for arg in args {
        if let Some((key, val)) = arg.split_once('=') {
            pairs.push((
                key.trim().to_string(),
                val.trim().trim_matches('"').to_string(),
            ));
        } else {
            positional += 1;
            let key = if positional == 1 { "source" } else { "symbol" };
            pairs.push((key.to_string(), arg.trim().trim_matches('"').to_string()));
        }
    }
    let resolved = pairs
        .iter()
        .find(|(key, _)| key == "_resolvedSource")
        .map(|(_, value)| value.clone())?;
    let refs: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    crate::java_hash::embed_css_var_name(&refs, &resolved)
}

fn push_prop(block: &mut DeclBlockIr, name: &str, value: &CssValue, line: u32) {
    let prop_name = dehyphenize(name);
    let rendered = render_value(value);
    // Java `processPropertyDescriptor` (StyleDef.java:566-569)
    // appends effect styles per declaration occurrence, no dedup;
    // the properties map below overwrites by name (lines 575-578).
    if prop_name.ends_with("Effect") {
        block.effects.push(prop_name.clone());
    }
    match block.props.iter_mut().find(|prop| prop.name == prop_name) {
        Some(prop) => {
            prop.value = rendered;
            prop.line = line;
        }
        None => block.props.push(StylePropIr {
            name: prop_name,
            value: rendered,
            line,
        }),
    }
}
