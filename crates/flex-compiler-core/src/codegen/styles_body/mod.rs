//! `_<Main>_Styles` body from the linked stylesheets (`StylesContainer` /
//! `StyleDef.vm` port).
//!
//! Inputs are the `defaults.css` texts of the linked SWCs (link order, the
//! caller's unit-encounter order). Sheets parse SWC-first then theme
//! sheets, input order within each group (see `styles_order`; the
//! reference's `HashSet` bucket walk over SWC defaults was
//! incidental). Each sheet's type selectors are qualified through the
//! SWC manifests, then only the selector blocks the closure reaches are
//! kept: class-only selectors and `global` always, type selectors when
//! their class is reachable. Advanced blocks follow `StyleDef` bucket
//! order (subject-bucket first encounter, then selector first encounter;
//! class-only selectors share the `global` bucket); legacy blocks keep
//! the `(global, class, type)` grouping. Each block's properties follow
//! first-insertion order over the property names.

mod merge;

use merge::{block_rule, merge_declaration};
use std::collections::{HashMap, HashSet};

use super::genco_render::{Tokens, quoted, render};

use flex_css::r#gen::{CodegenOptions, emit_style_def_class};
use flex_css::model::{CssValue, Declaration, Rule, StyleSheet};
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
    let origins: Vec<String> = input.sheets.iter().map(|sheet| sheet.0.clone()).collect();
    for &sheet_index in &super::styles_order::sheet_parse_order(&origins) {
        let (origin, text, _entries, replays) = &input.sheets[sheet_index];
        let mut sheet = flex_css::parse_stylesheet(text);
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
            // `AtEmbed.tokenizeAndResolveSource` augmentation (reference
            // order: symbol, _file, original, _resolvedSource, source, _line).
            // The relative source resolves against the stylesheet's own
            // archive when it contains the entry; otherwise against the
            // first linked archive that does (`mx.swc` has no
            // `Assets.swf`; the reference resolves it to
            // `framework.swc$Assets.swf`). This is Java's
            // `resolvedFile.getName()` (`AtEmbed.java:484-488`): a SWC
            // entry's `VirtualZipFile` name is `<zip path>$<entry>`
            // (`VirtualZipFile.java:187-188`), here `<origin>$<source>`.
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
            // Generated class name: Java appends
            // `"_" + resolved.hashCode()` for `_embed_css_` embeds
            // (`AtEmbed.java:208-215`) and hashes the same resolved
            // string in the attribute map (`AtEmbed.java:482-488`), so
            // the name derives from this `resolved`, with `original`
            // the truncated source (`AtEmbed.java:473-477,485`).
            let original_source = source.split('#').next().unwrap_or(&source);
            let class = flex_media::class_embed_css_name(original_source, &symbol, &resolved);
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
            let embed_pairs: [(&str, &str); 6] = [
                ("symbol", &symbol),
                ("_file", &file),
                ("original", &source),
                ("_resolvedSource", &resolved),
                ("source", &resolved),
                ("_line", &line),
            ];
            if !classes.iter().any(|c| c.name == class) {
                classes.push(EmbedClass {
                    code: embed_class_source(&class, &embed_pairs),
                    name: class.clone(),
                });
            }
            out.value = CssValue::Function {
                name: "Embed".to_string(),
                args: embed_pairs
                    .iter()
                    .map(|(key, value)| format!("{key}=\"{value}\""))
                    .collect(),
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
/// link time), built as genco-as3 tokens (FLEX-231). The reference
/// `EmbedClass.vm` header (license comment) is not reproduced; the
/// class/metadata token sequence is.
fn embed_class_source(class: &str, embed_pairs: &[(&str, &str)]) -> String {
    use genco_as3::helpers::{
        ClassItem, ExpressionStatementItem, FunctionItem, ImportDirectiveItem, MetadataItem,
        PackageItem, SuperCallItem,
    };

    let args: Vec<Tokens> = embed_pairs
        .iter()
        .map(|(key, value)| {
            let mut arg = Tokens::new();
            arg.append((*key).to_string());
            arg.append("=");
            arg.append(quoted(value));
            arg
        })
        .collect();
    let ctor = FunctionItem::tokens(
        "public",
        class,
        &[],
        None,
        &ExpressionStatementItem::tokens(&SuperCallItem::tokens(&[])),
    );
    let class_tokens = ClassItem::tokens("public", class, Some("mx.core.SpriteAsset"), &[], &ctor);
    let with_embed = MetadataItem::tokens("Embed", &args, &class_tokens);
    let body = MetadataItem::tokens("ExcludeClass", &[], &with_embed);
    render(&PackageItem::tokens_with_directives(
        "",
        &[ImportDirectiveItem::new("mx.core.SpriteAsset")],
        &body,
    ))
}
