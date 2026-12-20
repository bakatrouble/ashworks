//! `MxmlScanner.findElementType` lexer state machine
//! (`MxmlScanner.java:252-382`) plus the small scanner-state helpers
//! the tokenize loop threads through: scope-bound prefix sets and
//! tag-start lookup in the not-yet-consumed source region.

use std::collections::{HashMap, HashSet};

use super::Tok;
use super::scan::Lang;

/// `MxmlScanner.findElementType` lexer states
/// (`MxmlScanner.java:252-382`): the `LEX_FLEX2_PRIVATE` state skips
/// every element inside `<fx:Private>` (`:300-313`); the Flex-1 service
/// subtrees keep their
/// own special tokens (operation/request in a WebService, method/
/// arguments in a RemoteObject, request in an HTTPService); outside
/// them those tags downgrade to generic START_ELEMENT. Single state,
/// no stack — the Java scheme's documented nesting flaw, replicated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LexState {
    Flex2,
    Flex2Private,
    WebService,
    HttpService,
    RemoteObject,
}

pub(super) fn lex_suppresses(state: LexState, lang: Option<Lang>) -> bool {
    let Some(lang) = lang else {
        return false;
    };
    match state {
        LexState::Flex2Private => true,
        LexState::Flex2 => matches!(
            lang,
            Lang::Operation | Lang::Request | Lang::Method | Lang::Arguments
        ),
        LexState::WebService => matches!(lang, Lang::Method | Lang::Arguments),
        LexState::HttpService => matches!(lang, Lang::Operation | Lang::Method | Lang::Arguments),
        LexState::RemoteObject => matches!(lang, Lang::Operation | Lang::Request),
    }
}

/// Apply the lexer-state downgrade to one open token; returns the
/// pre-downgrade language kind (for the matching end-tag transition).
pub(super) fn apply_open_state(state: &mut LexState, tok: &mut Tok) -> Option<Lang> {
    let Tok::Open { lang, .. } = tok else {
        return None;
    };
    let base = *lang;
    if lex_suppresses(*state, base) {
        *lang = None;
    } else if *state == LexState::Flex2 {
        match base {
            Some(Lang::WebService) => *state = LexState::WebService,
            Some(Lang::HttpService) => *state = LexState::HttpService,
            Some(Lang::RemoteObject) => *state = LexState::RemoteObject,
            // `LEX_FLEX2_PRIVATE` entry (`MxmlScanner.java:286-290`):
            // everything up to the matching `END_PRIVATE` is skipped.
            Some(Lang::Private) => *state = LexState::Flex2Private,
            _ => {}
        }
    }
    base
}

/// Whether the scanner is inside a `<fx:Private>` subtree
/// (`LEX_FLEX2_PRIVATE`, `MxmlScanner.java:300-313`).
pub(super) fn in_private(state: LexState) -> bool {
    state == LexState::Flex2Private
}

pub(super) fn apply_close_state(state: &mut LexState, base: Option<Lang>) {
    let exited = matches!(
        (*state, base),
        (LexState::Flex2Private, Some(Lang::Private))
            | (LexState::WebService, Some(Lang::WebService))
            | (LexState::HttpService, Some(Lang::HttpService))
            | (LexState::RemoteObject, Some(Lang::RemoteObject))
    );
    if exited {
        *state = LexState::Flex2;
    }
}

pub(super) fn bound_prefixes(scopes: &[HashMap<String, String>]) -> HashSet<String> {
    scopes.iter().flat_map(|s| s.keys().cloned()).collect()
}

pub(super) fn find_tag_start(source: &str, region_start: usize, end: usize) -> usize {
    source
        .get(region_start..end)
        .and_then(|slice| slice.find('<'))
        .map_or(region_start, |rel| region_start + rel)
}
