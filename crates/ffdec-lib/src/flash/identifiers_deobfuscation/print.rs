// SPDX-License-Identifier: LGPL-3.0-or-later
//! Printable identifiers (Java `printIdentifier`
//! :688, `appendObfuscatedIdentifier` :642,
//! `fooString` :318, `clearCache` :941,
//! `writeCurrentScriptReplacements` :947).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::flash::action::as2::uninitialized_class_fields_detector::natural_compare;
use crate::flash::action::model::random_number_action_item::java_random_next_int;
use crate::flash::app_resources;
use crate::flash::swf::Swf;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::doc_comment_item::DocCommentItem;
use crate::graph::model::local_data::LocalData;

use super::escape::escape_o_identifier;
use super::valid::{
    assign_deobfuscated_identifier, is_valid_name, suggest_embed_dollar_hyphen_replacement,
};
use super::{
    FOO_CHARACTERS, FOO_JOIN_CHARACTERS, SAFE_CLASS_PREFIX, SAFE_PACKAGE_PREFIX,
    SAFE_STRING_PREFIX, auto_deobfuscate_identifiers,
};

thread_local! {
    /// AS2 printable-name memo (Java `as2NameCache`, :101).
    static AS2_NAME_CACHE: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    /// AS3 printable-name memo (Java `as3NameCache`, :106).
    static AS3_NAME_CACHE: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

/// Clears the printable-name caches (Java static
/// `clearCache`, :941-944).
pub fn clear_cache() {
    AS2_NAME_CACHE.with(|cache| cache.borrow_mut().clear());
    AS3_NAME_CACHE.with(|cache| cache.borrow_mut().clear());
}

fn name_cache_get(as3: bool, name: &str) -> Option<String> {
    if as3 {
        AS3_NAME_CACHE.with(|cache| cache.borrow().get(name).cloned())
    } else {
        AS2_NAME_CACHE.with(|cache| cache.borrow().get(name).cloned())
    }
}

fn name_cache_put(as3: bool, name: &str, value: &str) {
    let value = value.to_string();
    if as3 {
        AS3_NAME_CACHE.with(|cache| {
            cache.borrow_mut().insert(name.to_string(), value);
        });
    } else {
        AS2_NAME_CACHE.with(|cache| {
            cache.borrow_mut().insert(name.to_string(), value);
        });
    }
}

/// Replacement-map view (Java `Map<String,String>`
/// local or the SWF-wide live map).
enum IdentMap<'a> {
    Swf(&'a Swf),
    Local(Vec<(String, String)>),
}

impl IdentMap<'_> {
    fn get(&self, key: &str) -> Option<String> {
        match self {
            Self::Swf(swf) => swf.obfuscated_identifier(key),
            Self::Local(entries) => entries
                .iter()
                .find(|(entry_key, _)| entry_key == key)
                .map(|(_, value)| value.clone()),
        }
    }

    fn snapshot(&self) -> Vec<(String, String)> {
        match self {
            Self::Swf(swf) => swf.obfuscated_identifiers(),
            Self::Local(entries) => entries.clone(),
        }
    }

    fn put(&mut self, key: &str, value: &str) {
        match self {
            Self::Swf(swf) => swf.put_obfuscated_identifier(key.to_string(), value.to_string()),
            Self::Local(entries) => {
                if let Some(existing) = entries.iter_mut().find(|(entry_key, _)| entry_key == key) {
                    existing.1 = value.to_string();
                } else {
                    entries.push((key.to_string(), value.to_string()));
                }
            }
        }
    }
}

/// Generates a random string (Java static
/// `fooString`, :318; `java.util.Random` shared
/// generator).
#[must_use]
pub fn foo_string(first_uppercase: bool, rnd_size: i32) -> String {
    let len = usize::try_from(3 + java_random_next_int(rnd_size - 3)).unwrap_or(3);
    let consonants: Vec<char> = FOO_CHARACTERS.chars().collect();
    let vowels: Vec<char> = FOO_JOIN_CHARACTERS.chars().collect();
    let mut ret = String::with_capacity(len);
    for i in 0..len {
        let mut c = if i % 2 == 0 {
            consonants[usize::try_from(java_random_next_int(
                i32::try_from(consonants.len()).unwrap_or(i32::MAX),
            ))
            .unwrap_or(0)]
        } else {
            vowels[usize::try_from(java_random_next_int(
                i32::try_from(vowels.len()).unwrap_or(i32::MAX),
            ))
            .unwrap_or(0)]
        };
        if i == 0 && first_uppercase {
            c = c.to_uppercase().next().unwrap_or(c);
        }
        ret.push(c);
    }
    ret
}

/// Ensures the identifier is valid and if not,
/// uses paragraph syntax (Java static
/// `printIdentifier`, :688).
#[expect(
    clippy::implicit_hasher,
    reason = "Java Set<String> used-deobfuscations use the default hasher in the port"
)]
#[must_use]
pub fn print_identifier(
    swf: Option<&Swf>,
    used: &mut HashSet<String>,
    as3: bool,
    text: &str,
    valid_exceptions: &[&str],
) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut map = match swf {
        Some(swf_ref) => IdentMap::Swf(swf_ref),
        None => IdentMap::Local(Vec::new()),
    };
    if auto_deobfuscate_identifiers() {
        if let Some(existing) = map.get(text) {
            used.insert(text.to_string());
            return existing;
        }
        if text.starts_with(SAFE_STRING_PREFIX)
            || text.starts_with(SAFE_PACKAGE_PREFIX)
            || text.starts_with(SAFE_CLASS_PREFIX)
        {
            let entries = map.snapshot();
            let found_key = entries
                .iter()
                .find(|(_, value)| value == text)
                .map(|(key, _)| key.clone());
            match found_key {
                None => {
                    map.put(text, text);
                    return text.to_string();
                }
                Some(found_key) => {
                    if found_key == text {
                        return text.to_string();
                    }
                    let size = map.snapshot().len();
                    map.put(&found_key, &format!("{SAFE_STRING_PREFIX}{size}"));
                    map.put(text, text);
                    return text.to_string();
                }
            }
        }
    }
    if text.starts_with('\u{00A7}') && text.ends_with('\u{00A7}') {
        return text.to_string();
    }
    if valid_exceptions.contains(&text) {
        return text.to_string();
    }
    if let Some(cached) = name_cache_get(as3, text) {
        return cached;
    }
    if is_valid_name(as3, text, &[]) {
        name_cache_put(as3, text, text);
        return text.to_string();
    }
    // ASC/Flex embed stem$md5-int: illegal hyphen,
    // not obfuscation — always use stem
    // (independent of autoDeobfuscateIdentifiers).
    if as3 && suggest_embed_dollar_hyphen_replacement(text).is_some() {
        if let Some(existing) = map.get(text) {
            used.insert(text.to_string());
            name_cache_put(as3, text, &existing);
            return existing;
        }
        let replacement = assign_deobfuscated_identifier(text, &map.snapshot(), SAFE_STRING_PREFIX);
        map.put(text, &replacement);
        used.insert(text.to_string());
        name_cache_put(as3, text, &replacement);
        return replacement;
    }
    if auto_deobfuscate_identifiers() {
        let replacement = assign_deobfuscated_identifier(text, &map.snapshot(), SAFE_STRING_PREFIX);
        map.put(text, &replacement);
        used.insert(text.to_string());
        return replacement;
    }
    let ret = format!("\u{00A7}{}\u{00A7}", escape_o_identifier(text));
    name_cache_put(as3, text, &ret);
    ret
}

/// `printIdentifier` with no SWF and a scratch
/// used-set: the adapter form for output paths that
/// carry no SWF (Java passes `abc.getSwf()`; at the
/// shipped `autoDeobfuscateIdentifiers=false` the
/// SWF only feeds embed-name assignments, which the
/// scratch map still resolves deterministically).
#[must_use]
pub fn print_identifier_detached(as3: bool, text: &str) -> String {
    let mut used: HashSet<String> = HashSet::new();
    print_identifier(None, &mut used, as3, text, &[])
}

/// Printable type text (Java `TypeItem.appendTo`,
/// TypeItem.java:164-172): the full printable chain
/// when the bare last segment is in
/// `fully_qualified_names`, else the printable last
/// segment. A lone `*` chain stays bare (Java
/// `UnboundedTypeItem` prints `*` directly).
#[expect(
    clippy::implicit_hasher,
    reason = "Java Set<String> used-deobfuscations use the default hasher in the port"
)]
#[must_use]
pub fn print_type_text(
    used: &mut HashSet<String>,
    swf: Option<&Swf>,
    as3: bool,
    full: &crate::graph::dotted_chain::DottedChain,
    fully_qualified_names: &[crate::graph::dotted_chain::DottedChain],
) -> String {
    if full.len() == 1 && full.get_last() == "*" {
        return "*".to_string();
    }
    let last_chain =
        crate::graph::dotted_chain::DottedChain::parse_with_suffix(Some(full.get_last()));
    if fully_qualified_names.contains(&last_chain) {
        full.to_printable_string(used, swf, as3)
    } else {
        print_identifier(swf, used, as3, full.get_last(), &[])
    }
}

/// Appends one raw literal fragment to an erased tree
/// in its own dialect (whole-fragment template).
fn append_literal(out: &mut crate::graph::item_tokens::ItemTokens, text: &str) {
    use crate::graph::item_tokens::ItemTokens;
    match out {
        ItemTokens::As3(tokens) => genco::quote_in!(*tokens => $text),
        ItemTokens::As2(tokens) => genco::quote_in!(*tokens => $text),
    }
}

/// Appends an obfuscated identifier (Java static
/// `appendObfuscatedIdentifier`, :642).
#[expect(
    clippy::implicit_hasher,
    reason = "Java Set<String> used-deobfuscations use the default hasher in the port"
)]
pub fn append_obfuscated_identifier(
    swf: Option<&Swf>,
    used: &mut HashSet<String>,
    text: &str,
    out: &mut crate::graph::item_tokens::ItemTokens,
) {
    // ASC/Flex embed stem$md5-int: illegal hyphen,
    // not obfuscation — always use stem.
    if let Some(swf_ref) = swf
        && suggest_embed_dollar_hyphen_replacement(text).is_some()
    {
        used.insert(text.to_string());
        if let Some(existing) = swf_ref.obfuscated_identifier(text) {
            append_literal(out, &existing);
        } else {
            let replacement = assign_deobfuscated_identifier(
                text,
                &swf_ref.obfuscated_identifiers(),
                SAFE_STRING_PREFIX,
            );
            swf_ref.put_obfuscated_identifier(text.to_string(), replacement.clone());
            append_literal(out, &replacement);
        }
        return;
    }
    if auto_deobfuscate_identifiers()
        && let Some(swf_ref) = swf
    {
        used.insert(text.to_string());
        if let Some(existing) = swf_ref.obfuscated_identifier(text) {
            append_literal(out, &existing);
        } else {
            let replacement = assign_deobfuscated_identifier(
                text,
                &swf_ref.obfuscated_identifiers(),
                SAFE_STRING_PREFIX,
            );
            swf_ref.put_obfuscated_identifier(text.to_string(), replacement.clone());
            append_literal(out, &replacement);
        }
        return;
    }
    let escaped = format!("\u{00A7}{}\u{00A7}", escape_o_identifier(text));
    append_literal(out, &escaped);
}

/// Writes the current-script replacement comment
/// (Java static `writeCurrentScriptReplacements`,
/// :947). At the shipped default
/// (`autoDeobfuscateIdentifiers` false) this is a
/// no-op, as upstream.
#[expect(
    clippy::implicit_hasher,
    reason = "Java Set<String> used-deobfuscations use the default hasher in the port"
)]
pub fn write_current_script_replacements(
    out: &mut crate::graph::item_tokens::ItemTokens,
    used_deobfuscations: &HashSet<String>,
    swf: &Swf,
) {
    if used_deobfuscations.is_empty() {
        return;
    }
    if !auto_deobfuscate_identifiers() {
        return;
    }
    {
        // Line terminator in the sequential writer (no parent template rows).
        match out {
            crate::graph::item_tokens::ItemTokens::As3(tokens) => {
                genco::quote_in!(*tokens => $['\r']);
            }
            crate::graph::item_tokens::ItemTokens::As2(tokens) => {
                genco::quote_in!(*tokens => $['\r']);
            }
        }
        let mut comment_lines: Vec<String> = Vec::new();
        for obfuscated in used_deobfuscations {
            let Some(deobfuscated) = swf.obfuscated_identifier(obfuscated) else {
                continue;
            };
            if *obfuscated == deobfuscated {
                continue;
            }
            comment_lines.push(format!(
                "@identifier {deobfuscated} = \"{}\"",
                crate::flash::abc::avm2::instructions::asm_render::escape_pcode_string(obfuscated)
            ));
        }
        if comment_lines.is_empty() {
            return;
        }
        comment_lines.sort_by(|a, b| natural_compare(a, b));
        comment_lines.insert(
            0,
            app_resources::translate("decompilationWarning.obfuscatedIdentifiers"),
        );
        comment_lines.insert(
            1,
            app_resources::translate("decompilationWarning.replacementsFollow"),
        );
        let lines: Vec<Option<String>> = comment_lines.into_iter().map(Some).collect();
        let doc = DocCommentItem::from_lines(lines).tokens(&LocalData::empty());
        match out {
            crate::graph::item_tokens::ItemTokens::As3(tokens) => {
                let doc_toks = doc.into_as3();
                genco::quote_in!(*tokens => $doc_toks);
            }
            crate::graph::item_tokens::ItemTokens::As2(tokens) => {
                let doc_toks = doc.into_as2();
                genco::quote_in!(*tokens => $doc_toks);
            }
        }
    }
}
