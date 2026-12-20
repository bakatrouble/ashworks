//! `MxmlScanner` port: SAX event stream → classified tokens.

use std::collections::HashMap;

use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

use super::lexstate::LexState;
use super::scan::{push_text_segment, split_attributes, split_qualified};
use super::{ParseError, Tok};

/// `tokenize` output: tokens, language namespace, PI payloads, root
/// `xmlns` declarations.
pub(crate) type TokenizeOut = (Vec<Tok>, Option<String>, Vec<String>, Vec<(String, String)>);

#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "one match arm per SAX event kind, mirroring MxmlScanner's handler methods"
)]
pub(crate) fn tokenize(source: &str) -> Result<TokenizeOut, ParseError> {
    if let Some(error) = super::checks::leading_xml_pi_error(source) {
        return Err(error);
    }
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    // End-name checking stays off: the productions detect mismatched
    // closes themselves (`expect_close`), and leaf-text elements
    // (Style/Script) must surface child elements as tokens so the
    // grammar can reject them with the reference InvalidToken wording
    // (`flex2/compiler/mxml/InterfaceCompiler.java:2358`)
    // instead of a scanner mismatch.
    reader.config_mut().check_end_names = false;

    // Namespace scope stack; each entry maps prefix ("" = default) to URI.
    let mut scopes: Vec<HashMap<String, String>> = vec![HashMap::new()];
    // First language namespace seen (`MxmlScanner.languageNamespace`).
    let mut language_namespace: Option<String> = None;

    let mut toks = Vec::new();
    let mut pi_warnings: Vec<String> = Vec::new();
    let mut root_prefixes: Vec<(String, String)> = Vec::new();
    let mut recorded_root = false;
    let mut buf = Vec::new();
    let mut lex_state = LexState::Flex2;
    // Skipped-subtree tracking for `LEX_FLEX2_PRIVATE`
    // (`MxmlScanner.java:300-313`): qualified names of elements the
    // scanner skips inside `<fx:Private>`, plus the Private element's
    // own qualified name. Xerces still enforces XML nesting over the
    // skipped region, so mismatched skipped end tags stay fatal.
    let mut private_stack: Vec<String> = Vec::new();
    let mut private_qual = String::new();
    // XML nesting stack (qualified names as written): the SAX layer's
    // well-formedness condition for an end tag to reach the grammar
    // as a token (`MxmlScanner` consumes SAX events; Xerces fatals on
    // mismatched end tags before classification). The reader still
    // errors once extra end tags drive its own depth negative, so the
    // first mismatch is remembered and reported from that point with
    // the Xerces wording (`xml_expected` side).
    let mut xml_stack: Vec<String> = Vec::new();
    let mut pending_mismatch: Option<ParseError> = None;
    let mut depth: usize = 0;
    let mut seen_open = false;
    let mut prev_end: usize = 0;
    // Open character-data section (`MxmlScanner.java:755-832`):
    // reset at element boundaries.
    let mut last_text: Option<(bool, usize)> = None;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let (prefix, local) = split_qualified(e.name().as_ref());
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                let tag_start = super::lexstate::find_tag_start(source, prev_end, end);
                if let Some(error) = super::tagcheck::scan_start_tag(
                    source,
                    tag_start,
                    &super::lexstate::bound_prefixes(&scopes),
                ) {
                    return Err(error);
                }
                let (attrs, xmlns) = split_attributes(&e)?;
                if !recorded_root {
                    recorded_root = true;
                    root_prefixes.clone_from(&xmlns);
                }
                let mut tok = super::checks::register_open(
                    &mut scopes,
                    &mut language_namespace,
                    source,
                    end,
                    &prefix,
                    &local,
                    attrs,
                    &xmlns,
                    true,
                )?;
                let was_private = super::lexstate::in_private(lex_state);
                let base = super::lexstate::apply_open_state(&mut lex_state, &mut tok);
                let tok_qual = match &tok {
                    Tok::Open { tag, .. } => tag.qualified(),
                    Tok::Close { .. } | Tok::Text(..) => String::new(),
                };
                xml_stack.push(tok_qual.clone());
                if was_private {
                    // `SKIP_ELEMENT` (`MxmlScanner.java:606-609`): no
                    // token reaches the grammar; the name only feeds
                    // the skipped-region nesting check on end tags.
                    private_stack.push(tok_qual);
                } else {
                    if base == Some(super::scan::Lang::Private) {
                        private_qual = tok_qual;
                        private_stack.clear();
                    }
                    toks.push(tok);
                }
                depth += 1;
                seen_open = true;
                last_text = None;
            }
            Ok(Event::Empty(e)) => {
                let (prefix, local) = split_qualified(e.name().as_ref());
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                let tag_start = super::lexstate::find_tag_start(source, prev_end, end);
                if let Some(error) = super::tagcheck::scan_start_tag(
                    source,
                    tag_start,
                    &super::lexstate::bound_prefixes(&scopes),
                ) {
                    return Err(error);
                }
                let (attrs, extra) = split_attributes(&e)?;
                if !recorded_root {
                    recorded_root = true;
                    root_prefixes.clone_from(&extra);
                }
                let qualified = if prefix.is_empty() {
                    local.clone()
                } else {
                    format!("{prefix}:{local}")
                };
                let mut tok = super::checks::register_open(
                    &mut scopes,
                    &mut language_namespace,
                    source,
                    end,
                    &prefix,
                    &local,
                    attrs,
                    &extra,
                    false,
                )?;
                let was_private = super::lexstate::in_private(lex_state);
                let base = super::lexstate::apply_open_state(&mut lex_state, &mut tok);
                super::lexstate::apply_close_state(&mut lex_state, base);
                let tok_lang = match &tok {
                    Tok::Open { lang, .. } => *lang,
                    Tok::Close { .. } | Tok::Text(..) => None,
                };
                let (line, col) = super::checks::tag_position(source, end);
                if was_private {
                    // Skipped empty element: no tokens, except an
                    // empty `<fx:Private/>` whose end tag is the
                    // `END_PRIVATE` that exits the lex state (the
                    // single-state machine, `MxmlScanner.java:304-310`).
                    if base == Some(super::scan::Lang::Private) {
                        private_stack.clear();
                        toks.push(Tok::Close {
                            qualified,
                            lang: base,
                            well_formed: true,
                            xml_expected: None,
                            line,
                            col,
                        });
                    }
                } else {
                    toks.push(tok);
                    seen_open = true;
                    toks.push(Tok::Close {
                        qualified,
                        lang: tok_lang,
                        well_formed: true,
                        xml_expected: None,
                        line,
                        col,
                    });
                }
                last_text = None;
            }
            Ok(Event::End(e)) => {
                let qualified = e.name().as_ref().to_owned();
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                if let Some(error) = super::scan_fault::end_tag_error(source, prev_end, end) {
                    return Err(error);
                }
                let (line, col) = super::checks::tag_position(source, end);
                let (eprefix, elocal) = split_qualified(&qualified);
                let ens = scopes
                    .iter()
                    .rev()
                    .find_map(|s| s.get(&eprefix))
                    .cloned()
                    .unwrap_or_default();
                let base = super::scan::classify(&ens, &elocal);
                // SAX well-formedness over the whole document: the end
                // tag reaches the grammar as a classified token only
                // when it closes the innermost open element (Xerces
                // fatals otherwise, before `findElementType` runs).
                let well_formed = xml_stack.last().is_some_and(|top| top == &qualified);
                if well_formed {
                    xml_stack.pop();
                }
                let xml_expected = if well_formed {
                    None
                } else {
                    xml_stack.last().cloned()
                };
                if super::lexstate::in_private(lex_state) {
                    // Inside `<fx:Private>` the SAX layer still
                    // enforces XML nesting over the skipped region
                    // (`MxmlScanner.java:725-729` drops the token, not
                    // the Xerces fatal): a mismatched skipped end tag
                    // reports the innermost open skipped element.
                    if let Some(top) = private_stack.last()
                        && *top != qualified
                    {
                        return Err(ParseError::MismatchedEnd {
                            expected: top.clone(),
                            found: qualified,
                            line,
                            col: col.saturating_add(2),
                        });
                    }
                    let skipped = private_stack.pop();
                    depth = depth.saturating_sub(1);
                    scopes.pop();
                    if base == Some(super::scan::Lang::Private) {
                        // `END_PRIVATE` (`MxmlScanner.java:304-309`):
                        // leave the state and emit the terminator the
                        // `parsePrivate` production consumes. A nested
                        // Private ends the outer one here (single lex
                        // state, no stack), exactly like the reference.
                        super::lexstate::apply_close_state(&mut lex_state, base);
                        private_stack.clear();
                        toks.push(Tok::Close {
                            qualified,
                            lang: base,
                            well_formed,
                            xml_expected: None,
                            line,
                            col,
                        });
                    } else if skipped.is_none() {
                        // An ancestor end tag while Private is still
                        // open: the skipped region's innermost open
                        // element is the Private element itself.
                        return Err(ParseError::MismatchedEnd {
                            expected: private_qual.clone(),
                            found: qualified,
                            line,
                            col: col.saturating_add(2),
                        });
                    }
                } else {
                    // End-token kind after the lex-state downgrades
                    // (`MxmlScanner.java:295-296,331-338,354-375`):
                    // suppressed kinds surface as generic END_ELEMENT.
                    let lang = if well_formed && !super::lexstate::lex_suppresses(lex_state, base) {
                        base
                    } else {
                        None
                    };
                    if !well_formed && pending_mismatch.is_none() {
                        pending_mismatch = Some(ParseError::MismatchedEnd {
                            expected: xml_expected.clone().unwrap_or_default(),
                            found: qualified.clone(),
                            line,
                            col: col.saturating_add(2),
                        });
                    }
                    super::lexstate::apply_close_state(&mut lex_state, base);
                    depth = depth.saturating_sub(1);
                    scopes.pop();
                    toks.push(Tok::Close {
                        qualified,
                        lang,
                        well_formed,
                        xml_expected,
                        line,
                        col,
                    });
                }
                last_text = None;
            }
            Ok(Event::Text(e)) => {
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                let start = end.saturating_sub(e.as_ref().len());
                if depth > 0
                    && let Some(error) = super::refs::scan_text_region(source, start, end, false)
                {
                    return Err(error);
                }
                let (line, col) = super::checks::position_after(source, start);
                push_text_segment(
                    &mut toks,
                    &mut last_text,
                    e.xml_content(XmlVersion::Implicit1_0).into_owned(),
                    false,
                    line,
                    col,
                );
            }
            Ok(Event::CData(e)) => {
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                let content_start = end.saturating_sub(e.as_ref().len() + 3);
                super::tokenize_misc::cdata_block(
                    source,
                    end,
                    content_start,
                    &e,
                    depth,
                    seen_open,
                    &mut toks,
                    &mut last_text,
                )?;
            }
            Ok(Event::PI(e)) => {
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                if let Some(error) = super::scan_fault::xml_pi_error(source, prev_end, end) {
                    return Err(error);
                }
                // `MxmlScanner.processingInstruction`: warn + ignore
                // (the `<?xml …?>` declaration arrives as `Event::Decl`).
                pi_warnings.push(e.content().trim_start().to_string());
            }
            Ok(Event::Comment(e)) => {
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                let content_start = end.saturating_sub(e.as_ref().len() + 7);
                super::tokenize_misc::comment_block(source, end, content_start)?;
            }
            Ok(Event::Decl(_)) => {
                // `<?xml …?>` outside offset 0 arrives as a Decl event
                // too: the reserved-target rule applies identically
                // (the offset-0 declaration is allowed through).
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                if super::lexstate::find_tag_start(source, prev_end, end) > 0
                    && let Some(error) = super::scan_fault::xml_pi_error(source, prev_end, end)
                {
                    return Err(error);
                }
            }
            Ok(Event::DocType(_)) => {}
            Ok(Event::GeneralRef(e)) => {
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                let name = e.into_inner().into_owned();
                let start = end.saturating_sub(name.len() + 2);
                let text = super::tokenize_misc::reference_text(source, start, &name)?;
                let (line, col) = super::checks::position_after(source, start);
                push_text_segment(&mut toks, &mut last_text, text, false, line, col);
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                // The reader errors only once a mismatched end tag has
                // already driven its depth past the innermost open
                // element: report that first mismatch with the Xerces
                // wording instead of the trailing-markup remap.
                if let Some(mismatch) = &pending_mismatch {
                    return Err(mismatch.clone());
                }
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                return Err(super::scan_fault::normalize_xml_error(
                    e.to_string(),
                    source,
                    end,
                    prev_end,
                    depth,
                    seen_open,
                    &super::lexstate::bound_prefixes(&scopes),
                ));
            }
        }
        prev_end = usize::try_from(reader.buffer_position()).unwrap_or(prev_end);
        buf.clear();
    }
    Ok((toks, language_namespace, pi_warnings, root_prefixes))
}
