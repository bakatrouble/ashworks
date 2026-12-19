//! Rule-stream driver: `cssparser` events into [`StyleSheet`](crate::StyleSheet)
//! (the `StyleDocumentHandler` callback layer).

use cssparser::{
    AtRuleParser, CowRcStr, ParseError, Parser, ParserState, QualifiedRuleParser, RuleBodyParser,
    StyleSheetParser,
};

use crate::atrules::{
    build_font_face, parse_import, parse_namespace, split_media_queries, split_selectors,
};
use crate::decls::DeclCollector;
use crate::model::{Declaration, FlexError, MediaRule, NamespaceDecl, ParseWarning, Rule};
use crate::selector;
use crate::{StyleRule, StyledSelector};

/// Internal rule-stream driver. Style rules land in `sheet` (or in
/// `media_target` while an `@media` block is open); nested `@media` /
/// `@font-face` always go top-level, mirroring `StyleDocumentHandler`
/// ("at-rules are invalid inside of `@media`").
pub(crate) struct SheetDriver<'a> {
    pub(crate) sheet: &'a mut crate::StyleSheet,
    pub(crate) media_target: Option<MediaRule>,
}

/// `@namespace` / `@media` / `@font-face` / `@import` prelude, or anything
/// else kept verbatim for [`Rule::IgnoredAtRule`].
pub(crate) enum AtPrelude {
    Namespace(String),
    Media(String),
    FontFace,
    Import(String),
    Ignored { name: String, prelude: String },
}

impl<'i> QualifiedRuleParser<'i> for SheetDriver<'_> {
    type Prelude = String;
    type QualifiedRule = ();
    type Error = FlexError;

    /// The style-rule selector list, kept as raw text: real selector
    /// parsing happens in [`crate::selector`], not on the token stream.
    fn parse_prelude(&mut self, input: &mut Parser<'i>) -> Result<String, ParseError<FlexError>> {
        let position = input.position();
        while input.next_including_whitespace_and_comments().is_ok() {}
        Ok(input.slice_from(position).trim().to_string())
    }

    fn parse_block(
        &mut self,
        prelude: String,
        start: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<(), ParseError<FlexError>> {
        let line = start.source_location().line + 1;
        // Parse each comma-separated selector independently so one bad
        // apple doesn't spoil the group (Java logs per selector too).
        let mut selectors = Vec::new();
        for part in split_selectors(&prelude) {
            match selector::parse_selector_list(&part) {
                Ok(mut asts) => {
                    for ast in asts.drain(..) {
                        selectors.push(StyledSelector {
                            raw: part.clone(),
                            ast,
                            parcel: None,
                        });
                    }
                }
                Err(error) => {
                    // Shapes the Batik-parity check already reports
                    // (combinators, conditions) keep the port-only warning
                    // out of stderr; anything else still warns.
                    if !crate::check::check_owns_warning(&part) {
                        self.sheet.warnings.push(ParseWarning::new(
                            line,
                            format!("unsupported selector {part:?}: {error}"),
                        ));
                    }
                }
            }
        }

        let mut collector = DeclCollector::default();
        {
            let mut body = RuleBodyParser::new(input, &mut collector);
            let mut found = Vec::new();
            let mut errors = Vec::new();
            for result in body.by_ref() {
                match result {
                    Ok(declaration) => found.push(declaration),
                    Err((error, slice, location)) => errors.push(ParseWarning::new(
                        location.line + 1,
                        format!("skipping invalid declaration near {slice:?}: {error}"),
                    )),
                }
            }
            collector.decls.extend(found);
            collector.warnings.extend(errors);
        }
        let declarations = collector
            .decls
            .into_iter()
            .map(|raw| Declaration {
                name: raw.name,
                value: raw.value,
                important: raw.important,
                line: raw.line,
            })
            .collect::<Vec<_>>();
        self.sheet.warnings.extend(collector.warnings);

        if selectors.is_empty() {
            return Ok(());
        }
        let rule = StyleRule {
            selectors,
            declarations,
            line,
        };
        if let Some(media) = self.media_target.as_mut() {
            media.rules.push(rule);
        } else {
            self.sheet.rules.push(Rule::Style(rule));
        }
        Ok(())
    }
}

impl<'i> AtRuleParser<'i> for SheetDriver<'_> {
    type Prelude = AtPrelude;
    type AtRule = ();
    type Error = FlexError;

    fn parse_prelude(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
    ) -> Result<AtPrelude, ParseError<FlexError>> {
        let position = input.position();
        while input.next_including_whitespace_and_comments().is_ok() {}
        let raw = input.slice_from(position).trim().to_string();
        Ok(match name.to_string().to_ascii_lowercase().as_str() {
            "namespace" => AtPrelude::Namespace(raw),
            "media" => AtPrelude::Media(raw),
            "font-face" => AtPrelude::FontFace,
            "import" => AtPrelude::Import(raw),
            _ => AtPrelude::Ignored {
                name: name.to_string(),
                prelude: raw,
            },
        })
    }

    fn rule_without_block(&mut self, prelude: AtPrelude, start: &ParserState) -> Result<(), ()> {
        let line = start.source_location().line + 1;
        match prelude {
            AtPrelude::Namespace(raw) => match parse_namespace(&raw) {
                Some((prefix, uri)) => {
                    self.sheet
                        .namespaces
                        .push(NamespaceDecl { prefix, uri, line });
                }
                None => self.sheet.warnings.push(ParseWarning::new(
                    line,
                    format!("ignoring malformed @namespace {raw:?}"),
                )),
            },
            AtPrelude::Import(raw) => match parse_import(&raw) {
                Some(target) => self.sheet.rules.push(Rule::Import(target)),
                None => self.sheet.warnings.push(ParseWarning::new(
                    line,
                    format!("ignoring malformed @import {raw:?}"),
                )),
            },
            AtPrelude::FontFace => self.sheet.warnings.push(ParseWarning::new(
                line,
                "@font-face without a block is invalid".to_string(),
            )),
            AtPrelude::Media(raw) => self.sheet.warnings.push(ParseWarning::new(
                line,
                format!("@media without a block is invalid: {raw:?}"),
            )),
            AtPrelude::Ignored { name, prelude } => {
                self.sheet.rules.push(Rule::IgnoredAtRule { name, prelude });
            }
        }
        Ok(())
    }

    fn parse_block(
        &mut self,
        prelude: AtPrelude,
        start: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<(), ParseError<FlexError>> {
        let line = start.source_location().line + 1;
        match prelude {
            AtPrelude::Namespace(raw) => self.sheet.warnings.push(ParseWarning::new(
                line,
                format!("@namespace must not have a block: {raw:?}"),
            )),
            AtPrelude::Import(raw) => self.sheet.warnings.push(ParseWarning::new(
                line,
                format!("@import must not have a block: {raw:?}"),
            )),
            AtPrelude::Ignored { name, prelude } => {
                self.sheet.rules.push(Rule::IgnoredAtRule { name, prelude });
            }
            AtPrelude::FontFace => {
                // Java `_line` embed param = opening-brace line + 1
                // (input sits just past `{`: 0-based loc + 2).
                let hash_line = input.current_source_location().line + 2;
                let mut collector = DeclCollector::default();
                {
                    let mut body = RuleBodyParser::new(input, &mut collector);
                    let mut found = Vec::new();
                    let mut errors = Vec::new();
                    for result in body.by_ref() {
                        match result {
                            Ok(descriptor) => found.push(descriptor),
                            Err((error, slice, location)) => errors.push(ParseWarning::new(
                                location.line + 1,
                                format!(
                                    "skipping invalid @font-face descriptor near {slice:?}: {error}"
                                ),
                            )),
                        }
                    }
                    collector.decls.extend(found);
                    collector.warnings.extend(errors);
                }
                let declarations = collector
                    .decls
                    .into_iter()
                    .map(|raw| Declaration {
                        name: raw.name,
                        value: raw.value,
                        important: raw.important,
                        line: raw.line,
                    })
                    .collect::<Vec<_>>();
                let mut warnings = std::mem::take(&mut collector.warnings);
                let mut rule = build_font_face(declarations, line, &mut warnings);
                rule.hash_line = hash_line;
                self.sheet.warnings.extend(warnings);
                self.sheet.rules.push(Rule::FontFace(rule));
            }
            AtPrelude::Media(raw) => {
                let queries = split_media_queries(&raw);
                let outer = self.media_target.take();
                self.media_target = Some(MediaRule {
                    queries,
                    rules: Vec::new(),
                    line,
                });
                {
                    let mut inner = StyleSheetParser::new(input, &mut *self);
                    let mut errors = Vec::new();
                    for result in inner.by_ref() {
                        if let Err((error, slice, location)) = result {
                            errors.push(ParseWarning::new(
                                location.line + 1,
                                format!("skipping invalid @media rule near {slice:?}: {error}"),
                            ));
                        }
                    }
                    self.sheet.warnings.extend(errors);
                }
                #[expect(clippy::expect_used, reason = "media_target is set three lines above")]
                let finished = self.media_target.take().expect("media target set above");
                self.media_target = outer;
                self.sheet.rules.push(Rule::Media(finished));
            }
        }
        Ok(())
    }
}
