//! `flex-css`: `flash.css` + `flex2.compiler.css`
//! (`StyleParser`, `CssCompiler`).
//!
//! Tokenizer-to-rules layer over `cssparser` 0.38 + servo `selectors`
//! 0.43 (no lightningcss transformer): [`parse_stylesheet`] turns Flex CSS
//! source into a [`StyleSheet`], and [`group_by_subject`] reorganizes its
//! style rules the way `StyleModule.extractStyles` does (one bucket per
//! selector subject, media queries attached).
//!
//! Java mapping: `Parser` (Batik fork) + `StyleDocumentHandler` callbacks
//! become the `cssparser` `QualifiedRuleParser` / `AtRuleParser` impls on
//! the internal driver; `Descriptor.get*AsString` normalization lives in
//! [`crate::value`]; `StyleModule.convertSelector` lives in
//! [`crate::selector`]; matching (`StyleDef` applicability) in
//! [`crate::matching`].
//!
//! Codegen lives in [`crate::gen`]: emitters ported from the four
//! `flex2.compiler.css` Velocity templates (`StyleDef.vm`,
//! `StyleModule.vm`, `StyleLibrary.vm`, `FontFaceRules.vm`) that build
//! `genco-as3` tokens (structured items plus `quote!` templates) over
//! typed IR built from [`parse_stylesheet`] + [`group_by_subject`]
//! output, driven by [`crate::gen::build_style_defs`].
//!
//! Unsupported input never aborts the parse: bad selectors, bad values and
//! skipped at-rules are recorded as [`ParseWarning`]s, mirroring the SAC
//! `ErrorHandler.warning` / `SelectorTypeNotSupported` /
//! `ConditionTypeNotSupported` path.

pub mod check;
pub mod r#gen;
pub mod matching;
pub mod model;
pub mod name_hash;
pub mod selector;
pub mod value;

pub use check::{CheckLevel, CssCheck, CssDiag, check_stylesheet, check_stylesheet_compat};

pub use matching::{FlexElement, rule_matches, selector_matches};
pub use model::{
    CssValue, Declaration, FlexError, FontFaceRule, FontSource, MediaRule, NamespaceDecl,
    ParseWarning, Rule, StyleRule, StyleSheet, StyledSelector,
};
pub use selector::{CompoundSelector, SelectorAst};

mod atrules;
mod decls;
mod driver;
mod selector_bridge;

use cssparser::{Parser, StyleSheetParser};
use driver::SheetDriver;

/// Parse a whole Flex CSS stylesheet (file or `<mx:Style>` block).
///
/// Pass 1 walks the `cssparser` rule stream, collecting `@namespace`
/// declarations, style rules (selector AST + normalized declarations),
/// `@media` groups, `@font-face` rules, `@import` targets and unknown
/// at-rules. Pass 2 compiles every selector AST against the complete
/// namespace table ([`SelectorAst::to_selectors`]); unknown prefixes degrade
/// to local-name matches with a warning, unsupported selectors keep
/// `parcel: None` and are skipped by matching.
#[must_use]
pub fn parse_stylesheet(css: &str) -> StyleSheet {
    let mut sheet = StyleSheet::default();
    {
        let mut parser = Parser::new(css);
        let mut driver = SheetDriver {
            sheet: &mut sheet,
            media_target: None,
        };
        let mut top = StyleSheetParser::new(&mut parser, &mut driver);
        let mut errors = Vec::new();
        for result in top.by_ref() {
            if let Err((error, slice, location)) = result {
                errors.push(ParseWarning::new(
                    location.line + 1,
                    format!("skipping invalid rule near {slice:?}: {error}"),
                ));
            }
        }
        driver.sheet.warnings.extend(errors);
    }

    // Second pass: namespaces are all known now.
    let namespaces = sheet.namespaces.clone();
    let mut conversion = Vec::new();
    for rule in &mut sheet.rules {
        match rule {
            Rule::Style(style) => compile_rule(style, &namespaces, &mut conversion),
            Rule::Media(media) => {
                for style in &mut media.rules {
                    compile_rule(style, &namespaces, &mut conversion);
                }
            }
            Rule::FontFace(_) | Rule::Import(_) | Rule::IgnoredAtRule { .. } => {}
        }
    }
    sheet.warnings.extend(conversion);
    // Source order for diagnostics.
    sheet.warnings.sort_by_key(|w| w.line);
    sheet
}

fn compile_rule(
    rule: &mut StyleRule,
    namespaces: &[NamespaceDecl],
    warnings: &mut Vec<ParseWarning>,
) {
    for selector in &mut rule.selectors {
        match selector.ast.to_selectors(namespaces, warnings, rule.line) {
            Ok(compiled) => selector.parcel = Some(compiled),
            Err(error) => {
                warnings.push(ParseWarning::new(
                    rule.line,
                    format!("unsupported selector {:?}: {error}", selector.raw),
                ));
                selector.parcel = None;
            }
        }
    }
}

/// One subject bucket: the `StyleDef` equivalent.
///
/// `subject` is the right-most type name of the selector chain
/// (`StyleDeclaration.subject`); `""` with `is_global == true` is the
/// global bucket (class-only / universal selectors, Java's typeless
/// `StyleDef`). `entries` keeps source order within the bucket.
#[derive(Clone, Debug)]
pub struct SubjectGroup<'a> {
    pub subject: String,
    pub is_global: bool,
    pub entries: Vec<SubjectEntry<'a>>,
}

/// One rule occurrence within a subject bucket.
#[derive(Clone, Debug)]
pub struct SubjectEntry<'a> {
    /// Raw selector text as written.
    pub selector: &'a str,
    pub declarations: &'a [Declaration],
    /// Media queries when the rule lives inside `@media`, else `None`.
    /// Mirrors `StyleDeclarationBlock.mediaList`.
    pub media: Option<&'a [String]>,
    /// Sheet-wide source order (selector occurrences in rule order);
    /// lets advanced grouping re-interleave buckets Java merges by key
    /// (`StyleModule.addAdvancedSelectorToStyleDef`).
    pub index: usize,
}

/// Reorganize a parsed sheet by selector subject, mirroring
/// `StyleModule.extractStyles` (minus codegen): every style rule —
/// top-level and `@media`-nested — lands in its subject's bucket, first
/// subject seen wins the ordering (like Java's `LinkedHashMap`).
#[must_use]
pub fn group_by_subject(sheet: &StyleSheet) -> Vec<SubjectGroup<'_>> {
    let mut groups: Vec<SubjectGroup<'_>> = Vec::new();
    let mut index = 0usize;
    for rule in &sheet.rules {
        match rule {
            Rule::Style(style) => push_rule(&mut groups, style, None, &mut index),
            Rule::Media(media) => {
                for style in &media.rules {
                    push_rule(
                        &mut groups,
                        style,
                        Some(media.queries.as_slice()),
                        &mut index,
                    );
                }
            }
            Rule::FontFace(_) | Rule::Import(_) | Rule::IgnoredAtRule { .. } => {}
        }
    }
    groups
}

fn push_rule<'a>(
    groups: &mut Vec<SubjectGroup<'a>>,
    rule: &'a StyleRule,
    media: Option<&'a [String]>,
    next_index: &mut usize,
) {
    for selector in &rule.selectors {
        let subject = selector
            .ast
            .parts
            .last()
            .map_or_default(|part| part.subject().to_string());
        let position = groups
            .iter()
            .position(|group| group.subject == subject && group.is_global == subject.is_empty());
        let index = if let Some(index) = position {
            index
        } else {
            groups.push(SubjectGroup {
                subject: subject.clone(),
                is_global: subject.is_empty(),
                entries: Vec::new(),
            });
            groups.len() - 1
        };
        groups[index].entries.push(SubjectEntry {
            selector: selector.raw.as_str(),
            declarations: rule.declarations.as_slice(),
            media,
            index: *next_index,
        });
        *next_index += 1;
    }
}
