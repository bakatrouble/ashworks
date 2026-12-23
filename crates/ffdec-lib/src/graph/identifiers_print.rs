// SPDX-License-Identifier: LGPL-3.0-or-later
//! Token-append identifier printing (Java
//! `appendObfuscatedIdentifier` :642,
//! `fooString` :318, `writeCurrentScriptReplacements`
//! :947, `TypeItem.appendTo` printable type text):
//! the graph-side tail of the printable identifiers
//! surface; the pure print/escape/valid core lives
//! in `crate::identifiers`.

use std::collections::HashSet;

use crate::app_resources;
use crate::dotted_chain::DottedChain;
use crate::graph::action_model::random_number_action_item::java_random_next_int;
use crate::graph::avm2_instructions::asm_render::escape_pcode_string;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::doc_comment_item::DocCommentItem;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::identifiers::escape::escape_o_identifier;
use crate::identifiers::natural_compare::natural_compare;
use crate::identifiers::print::print_identifier;
use crate::identifiers::valid::{
    assign_deobfuscated_identifier, suggest_embed_dollar_hyphen_replacement,
};
use crate::identifiers::{
    FOO_CHARACTERS, FOO_JOIN_CHARACTERS, SAFE_STRING_PREFIX, auto_deobfuscate_identifiers,
};
use crate::swf::Swf;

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
/// Appends one raw literal fragment to an erased tree
/// in its own dialect (whole-fragment template).
fn append_literal(out: &mut ItemTokens, text: &str) {
    out.append_suffix(text);
}
/// Appends an obfuscated identifier (Java static
/// `appendObfuscatedIdentifier`, :642).
pub fn append_obfuscated_identifier<S: std::hash::BuildHasher>(
    swf: Option<&Swf>,
    used: &mut HashSet<String, S>,
    text: &str,
    out: &mut ItemTokens,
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
pub fn write_current_script_replacements<S: std::hash::BuildHasher>(
    out: &mut ItemTokens,
    used_deobfuscations: &HashSet<String, S>,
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
        out.append_suffix("\n");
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
                escape_pcode_string(obfuscated)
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
        let doc =
            DocCommentItem::from_lines(lines).tokens(&SharedContext::empty(), &RenderState::new());
        match out {
            ItemTokens::As3(_) => {
                let text = doc.render_as3();
                out.append_suffix(&text);
            }
            ItemTokens::As2(_) => {
                let text = doc.render_as2();
                out.append_suffix(&text);
            }
        }
    }
}

/// Printable type text (Java `TypeItem.appendTo`,
/// TypeItem.java:164-172): the full printable chain
/// when the bare last segment is in
/// `fully_qualified_names`, else the printable last
/// segment. A lone `*` chain stays bare (Java
/// `UnboundedTypeItem` prints `*` directly).
#[must_use]
pub fn print_type_text<S: std::hash::BuildHasher>(
    used: &mut HashSet<String, S>,
    swf: Option<&Swf>,
    as3: bool,
    full: &DottedChain,
    fully_qualified_names: &[DottedChain],
) -> String {
    if full.len() == 1 && full.get_last() == "*" {
        return "*".to_string();
    }
    let last_chain = DottedChain::parse_with_suffix(Some(full.get_last()));
    if fully_qualified_names.contains(&last_chain) {
        full.to_printable_string(used, swf, as3)
    } else {
        print_identifier(swf, used, as3, full.get_last(), &[])
    }
}
