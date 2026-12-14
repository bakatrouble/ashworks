//! `_<Main>_Styles` body from the linked stylesheets (`StylesContainer` /
//! `StyleDef.vm` port).
//!
//! Inputs are the `defaults.css` texts of the linked SWCs (link order, the
//! caller's unit-encounter order). Sheets parse in the reference order (the
//! `HashSet<VirtualFile>` bucket walk of `PreLink.locateStyleDefaults`, see
//! `styles_order`). Each sheet's type selectors are qualified through the
//! SWC manifests, then only the selector blocks the closure reaches are
//! kept: class-only selectors and `global` always, type selectors when
//! their class is reachable. Advanced blocks follow Java `StyleDef` bucket
//! order (subject-bucket first encounter, then selector first encounter;
//! class-only selectors share the `global` bucket); legacy blocks keep
//! the `(global, class, type)` grouping. Each block's properties follow
//! Java `HashMap` iteration order over the property names.

use std::collections::{HashMap, HashSet};

use flex_css::r#gen::{CodegenOptions, emit_style_def_class};
use flex_css::model::{CssValue, Declaration, Rule, StyleRule, StyleSheet, StyledSelector};
use flex_css::selector::SelectorAst;

/// Inputs to [`styles_body`].
pub struct StyleBodyInput<'a> {
    /// Qualified class name of the styles unit (`_Main_Styles`).
    pub class_name: &'a str,
    /// `(origin, css text, archive entry names, replays)` per sheet, in
    /// load order (SWC `defaults.css` sheets, then theme sheets). `replays`
    /// is the cumulative number of times the reference's PreLink passes
    /// parse the sheet by the pass that last regenerates the styles
    /// source: SWC sheets accumulate in the defaults list (1 + 2 parses,
    /// `CompilerConfiguration.addDefaultsCssFiles` prepends per pass),
    /// theme sheets parse once per pass (1 + 1).
    pub sheets: &'a [(String, String, Vec<String>, usize)],
    /// `(namespace uri, local name)` → dotted qualified class.
    pub manifest: &'a HashMap<(String, String), String>,
    /// Dotted qualified class names the closure reaches.
    pub reachable: &'a HashSet<String>,
    /// Flex 4 advanced template vs Flex 3 legacy template
    /// (compatibility >= 4.0 qualifies type selectors).
    pub advanced: bool,
}

/// Legacy-mode block group: `global` first, class-only next, type last.
const GROUP_GLOBAL: u8 = 0;
const GROUP_CLASS: u8 = 1;
const GROUP_TYPE: u8 = 2;

/// One generated asset class a `Embed(source="….swf", symbol=…)` value binds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbedClass {
    /// Generated class name (`flex_media::class_embed_css_name`).
    pub name: String,
    /// Full AS3 source of the generated unit.
    pub code: String,
}

/// The styles source plus the embed classes its body references.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StylesBody {
    pub code: String,
    pub embed_classes: Vec<EmbedClass>,
}

/// Emit the `_<Main>_Styles` source and its embed classes.
#[must_use]
pub fn styles_body(input: &StyleBodyInput<'_>) -> StylesBody {
    let resolve = |uri: &str, name: &str| {
        input
            .manifest
            .get(&(uri.to_string(), name.to_string()))
            .cloned()
    };
    let mut blocks: Vec<Block> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut embed_classes: Vec<EmbedClass> = Vec::new();
    // Total `Embed(…)` declarations across the source sheets: the
    // reference's embed map is built over every sheet embed (large
    // sheets resize past cap16), so the bucket simulation sizes by
    // this total, not by the emitted subset.
    let mut embed_total: usize = 0;
    let origins: Vec<String> = input.sheets.iter().map(|sheet| sheet.0.clone()).collect();
    for &sheet_index in &super::styles_order::sheet_parse_order(&origins) {
        let (origin, text, _entries, replays) = &input.sheets[sheet_index];
        let mut sheet = flex_css::parse_stylesheet(text);
        // Embed total counts each logical sheet once (the reference embed
        // map keys by property name, so re-parses add no new entries).
        for rule in &sheet.rules {
            if let Rule::Style(style) = rule {
                embed_total += style
                    .declarations
                    .iter()
                    .filter(|decl| {
                        matches!(
                            &decl.value,
                            CssValue::Function { name, .. } if name == "Embed"
                        )
                    })
                    .count();
            }
        }
        flex_css::r#gen::qualify_sheet(&mut sheet, &resolve);
        // Java re-parses the sheet on every PreLink pass into the same
        // persistent StyleDef (`StylesContainer.loadDefaultStyles`):
        // properties overwrite in the map, effect styles append (see
        // `merge_declaration`), so replay the merge `replays` times.
        for _ in 0..(*replays).max(1) {
            for rule in &sheet.rules {
                let Rule::Style(style) = rule else { continue };
                for selector in &style.selectors {
                    let Some((group, key)) =
                        group_of(&selector.ast, input.reachable, input.advanced)
                    else {
                        continue;
                    };
                    let bucket = super::styles_order::bucket_key(&selector.ast);
                    let slot = *index.entry(key.clone()).or_insert_with(|| {
                        blocks.push(Block {
                            key: key.clone(),
                            group,
                            bucket,
                            rank: 0,
                            ast: selector.ast.clone(),
                            declarations: Vec::new(),
                        });
                        blocks.len() - 1
                    });
                    for decl in &style.declarations {
                        let decl = embed_value(decl, origin, input.sheets, &mut embed_classes);
                        merge_declaration(&mut blocks[slot].declarations, &decl);
                    }
                }
            }
        }
    }
    if input.advanced {
        // Java `LinkedHashMap` subject-bucket order (`StyleModule.java:85`,
        // `StylesContainer.java:205`): buckets in first-encounter order,
        // selectors within a bucket in first-encounter order (stable sort).
        let mut ranks: HashMap<String, usize> = HashMap::new();
        for block in &mut blocks {
            let next = ranks.len();
            block.rank = *ranks.entry(block.bucket.clone()).or_insert(next);
        }
        blocks.sort_by_key(|block| block.rank);
    } else {
        blocks.sort_by_key(|block| block.group);
    }
    let sheet = StyleSheet {
        namespaces: Vec::new(),
        rules: blocks.into_iter().map(block_rule).collect(),
        warnings: Vec::new(),
    };
    let opts = CodegenOptions {
        advanced: input.advanced,
        allow_duplicate_default_style_declarations: false,
        module_name: input.class_name.to_string(),
        embed_total,
    };
    StylesBody {
        code: emit_style_def_class(input.class_name, &sheet, &opts).code,
        embed_classes,
    }
}

/// One merged selector block before emission.
struct Block {
    key: String,
    group: u8,
    /// Advanced-mode Java subject bucket (`styles_order::bucket_key`).
    bucket: String,
    /// Advanced-mode bucket rank by first encounter (assigned post-merge).
    rank: usize,
    ast: SelectorAst,
    declarations: Vec<Declaration>,
}

/// `(group, subject key)` of a selector, or `None` when the closure
/// does not reach it. Legacy mode matches type subjects by local name
/// only (the reference strips packages from defNames when
/// `qualifiedTypeSelectors` is false), so any reachable definition
/// with the same local name admits the subject.
///
/// Java's legacy `addConditionalSelector` treats a class condition on
/// a type (`Button.emphasized`) as a *class* subject (`emphasized`):
/// it is always kept, independent of type reachability. Its
/// `ClassReference` skins then pull the owning component on the next
/// PreLink round (`DefaultButtonSkin` → `Button`).
fn group_of(
    ast: &SelectorAst,
    reachable: &HashSet<String>,
    advanced: bool,
) -> Option<(u8, String)> {
    if !advanced && ast.parts.len() == 1 {
        let part = &ast.parts[0];
        if part.classes.len() == 1
            && part.id.is_none()
            && part.pseudo_classes.is_empty()
            && part.type_name.is_some()
        {
            return Some((GROUP_CLASS, format!(".{}", part.classes[0])));
        }
    }
    // The subject is the right-most compound naming a type (`#id` / `.class`
    // compounds after it do not change the block's class).
    let subject = ast
        .parts
        .iter()
        .rev()
        .find(|part| part.type_name.is_some())
        .or_else(|| ast.parts.last())?;
    let group = match subject.type_name.as_deref() {
        None => GROUP_CLASS,
        Some("global") => GROUP_GLOBAL,
        Some(name) if name.contains('.') && reachable.contains(name) => GROUP_TYPE,
        Some(name) if !advanced && name.contains('.') => {
            let local = name.rsplit('.').next().unwrap_or(name);
            if reachable
                .iter()
                .any(|r| r.rsplit('.').next() == Some(local))
            {
                GROUP_TYPE
            } else {
                return None;
            }
        }
        Some(_) => return None,
    };
    Some((group, selector_key(ast)))
}

/// Identity of a selector block: the compounds joined by spaces.
fn selector_key(ast: &SelectorAst) -> String {
    ast.parts
        .iter()
        .map(|part| {
            let mut text = part.type_name.clone().unwrap_or_default();
            for class in &part.classes {
                text.push('.');
                text.push_str(class);
            }
            // Pseudo-class conditions distinguish otherwise identical
            // type subjects (`SkinnableTextBase:normalWithPrompt` vs
            // `:disabledWithPrompt`); Java keeps one declaration per
            // selector.
            for pseudo in &part.pseudo_classes {
                text.push(':');
                text.push_str(pseudo);
            }
            text
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `Embed(source="….swf", symbol="…")` values bind the generated embed class
/// (`_class_embed_css_…`, a `SpriteAsset` subclass, the reference's carrier);
/// the declaration keeps its `Embed(…)` value (the styles class declares the
/// mangled embed var, mirroring `AtEmbed.tokenizeAndResolveSource` arg
/// augmentation) and the linker binds the SWC symbol to the class name.
/// Other embeds render as `null` (documented gap: image/font carriers).
fn embed_value(
    decl: &Declaration,
    origin: &str,
    sheets: &[(String, String, Vec<String>, usize)],
    classes: &mut Vec<EmbedClass>,
) -> Declaration {
    let mut out = decl.clone();
    let CssValue::Function { name, args } = &decl.value else {
        return out;
    };
    if name != "Embed" {
        return out;
    }
    let arg = |key: &str| {
        args.iter().find_map(|arg| {
            let (k, v) = arg.split_once('=')?;
            (k.trim() == key).then(|| v.trim().trim_matches('"').to_string())
        })
    };
    let source = arg("source").unwrap_or_default();
    let swf = source.to_ascii_lowercase().ends_with(".swf");
    match (swf, arg("symbol")) {
        (true, Some(symbol)) => {
            let class = flex_media::class_embed_css_name(&symbol);
            // `AtEmbed.tokenizeAndResolveSource` augmentation (reference
            // order: symbol, _file, original, _resolvedSource, source, _line).
            // The relative source resolves against the stylesheet's own
            // archive when it contains the entry; otherwise against the
            // first linked archive that does (`mx.swc` has no
            // `Assets.swf`; the reference resolves it to
            // `framework.swc$Assets.swf`).
            let own_contains = sheets
                .iter()
                .any(|(o, _, entries, _)| o == origin && entries.iter().any(|e| e == &source));
            let resolved_origin = if own_contains {
                origin
            } else {
                sheets
                    .iter()
                    .find(|(_, _, entries, _)| entries.iter().any(|e| e == &source))
                    .map_or(origin, |(o, _, _, _)| o.as_str())
            };
            let resolved = format!("{resolved_origin}${source}");
            // SWC sheets attribute embeds to `<swc>$defaults.css`; theme
            // file sheets (origin already a `.css` path/entry) keep theirs.
            let file = if std::path::Path::new(origin)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("css"))
            {
                origin.to_string()
            } else {
                format!("{origin}$defaults.css")
            };
            let line = decl.line.to_string();
            let embed_args = [
                format!("symbol=\"{symbol}\""),
                format!("_file=\"{file}\""),
                format!("original=\"{source}\""),
                format!("_resolvedSource=\"{resolved}\""),
                format!("source=\"{resolved}\""),
                format!("_line=\"{line}\""),
            ];
            if !classes.iter().any(|c| c.name == class) {
                classes.push(EmbedClass {
                    code: embed_class_source(&class, &embed_args),
                    name: class.clone(),
                });
            }
            out.value = CssValue::Function {
                name: "Embed".to_string(),
                args: embed_args.to_vec(),
            };
        }
        _ => {
            out.value = CssValue::Function {
                name: "ClassReference".to_string(),
                args: Vec::new(),
            };
        }
    }
    out
}

/// Source of one generated embed class: an unbound `SpriteAsset` subclass
/// carrying the resolved `[Embed(…)]` metadata (the SWC symbol binds at
/// link time).
fn embed_class_source(class: &str, embed_args: &[String]) -> String {
    let attrs = embed_args.join(", ");
    format!(
        "package \n{{\n\nimport mx.core.SpriteAsset;\n\n[ExcludeClass]\n[Embed({attrs})]\n\npublic class {class} extends mx.core.SpriteAsset \n{{\n    public function {class}() \n    {{ \n\t    super(); \n    }}\n\n}}\n\n}}\n"
    )
}

/// Later declarations of the same property replace earlier ones in the
/// properties map (Java `StyleDef.java:575-578`), but `*Effect` styles
/// append per occurrence with no dedup (lines 566-569): the reference
/// re-parses sheets every PreLink pass, so effect pushes repeat.
fn merge_declaration(declarations: &mut Vec<Declaration>, decl: &Declaration) {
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
fn block_rule(block: Block) -> Rule {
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
