//! Declaration merge + block emission order (split from `styles_body`).

use flex_css::model::{Declaration, Rule, StyleRule, StyledSelector};

use super::Block;

/// Later declarations of the same property replace earlier ones in the
/// properties map (Java `StyleDef.java:575-578`), but `*Effect` styles
/// append per occurrence with no dedup (lines 566-569): the reference
/// re-parses sheets every PreLink pass, so effect pushes repeat.
pub(super) fn merge_declaration(declarations: &mut Vec<Declaration>, decl: &Declaration) {
    let name = flex_css::r#gen::dehyphenize(&decl.name);
    if name.ends_with("Effect") {
        declarations.push(decl.clone());
        return;
    }
    match declarations
        .iter_mut()
        .find(|existing| flex_css::r#gen::dehyphenize(&existing.name) == name)
    {
        Some(existing) => *existing = decl.clone(),
        None => declarations.push(decl.clone()),
    }
}

/// Turn one block into a style rule, declarations in `HashMap` order.
///
/// The Java properties map holds unique names (first-insertion order), so
/// the bucket simulation runs over unique names only; duplicate effect
/// declarations round-robin in that order, preserving both the map order
/// (first occurrence) and the effect-list append order (per replay).
pub(super) fn block_rule(block: Block) -> Rule {
    let mut unique: Vec<String> = Vec::new();
    let mut by_name: Vec<Vec<usize>> = Vec::new();
    for (i, decl) in block.declarations.iter().enumerate() {
        let name = flex_css::r#gen::dehyphenize(&decl.name);
        if let Some(slot) = unique.iter().position(|u| *u == name) {
            by_name[slot].push(i);
        } else {
            unique.push(name);
            by_name.push(vec![i]);
        }
    }
    let order = flex_media::hashmap_iteration_order(&unique);
    let rounds = by_name.iter().map(Vec::len).max().unwrap_or(0);
    let mut declarations = Vec::with_capacity(block.declarations.len());
    for round in 0..rounds {
        for &slot in &order {
            if let Some(&i) = by_name[slot].get(round) {
                declarations.push(block.declarations[i].clone());
            }
        }
    }
    Rule::Style(StyleRule {
        selectors: vec![StyledSelector {
            raw: block.key,
            ast: block.ast,
            parcel: None,
        }],
        declarations,
        line: 0,
    })
}
