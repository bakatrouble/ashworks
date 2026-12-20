//! Advanced (Flex 4+) StyleDef bucket construction (split from `defs`).

use std::collections::HashMap;

use crate::group_by_subject;
use crate::model::StyleSheet;
use crate::selector::SelectorAst;

use super::defs::{chain_from_ast, push_prop, selector_string};
use super::ir::{AdvancedDeclIr, DeclBlockIr, StyleDefIr};
use super::media_list::render_media_list;

pub(super) struct AdvancedRow<'a> {
    key: String,
    value: String,
    entry: crate::SubjectEntry<'a>,
}

fn advanced_rows<'a>(
    asts: &HashMap<&str, &SelectorAst>,
    sheet: &'a StyleSheet,
) -> Vec<AdvancedRow<'a>> {
    // gates the `stylesRoot` reset on that subject.
    let mut rows: Vec<AdvancedRow<'a>> = Vec::new();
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
            rows.push(AdvancedRow { key, value, entry });
        }
    }
    rows.sort_by_key(|row| row.entry.index);
    rows
}

pub(super) fn build_advanced(
    asts: &HashMap<&str, &SelectorAst>,
    sheet: &StyleSheet,
) -> Vec<StyleDefIr> {
    // Java bucketing (`StyleModule.addAdvancedSelectorToStyleDef`,
    // StyleModule.java:535-560): the bucket key is the rightmost
    // selector value with `"*"` folded to `"global"`, while the
    // `StyleDef` subject keeps the first-seen value (`"*"` for
    // class/id/pseudo/universal selectors, `"global"` only when a
    // `global` selector created the bucket). `StyleModule.vm:275-279`
    let rows = advanced_rows(asts, sheet);
    let mut defs: Vec<StyleDefIr> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for row in rows {
        let bucket = if let Some(index) = keys.iter().position(|key| *key == row.key) {
            index
        } else {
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
            let media = entry.media.map(render_media_list);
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
                            prop.value.clone_from(value);
                            prop.line = *line;
                        }
                    }
                }
            }
        }
    }
    defs
}
