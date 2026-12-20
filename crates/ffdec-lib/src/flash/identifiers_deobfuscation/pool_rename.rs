// SPDX-License-Identifier: LGPL-3.0-or-later
//! Pool-level renaming over one ABC (Java
//! `AVM2Deobfuscation.deobfuscateName` :302-326 +
//! `deobfuscatePackageName` :217-246 +
//! `fooString` :161-188) operating directly on
//! the in-tree `ash_abc_core::structured::Abc` so every
//! reference index sees the change; generated
//! names use the shared [`super::swf_rename`]
//! state (one map per SWF).

use std::collections::{HashMap, HashSet};

use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::structured::Abc;

use crate::flash::abc::rename_type::RenameType;
use crate::flash::helpers::get_next_id;
use crate::flash::helpers::utf8_helper::utf8_decode;
use crate::flash::identifiers_deobfuscation::valid::is_reserved_word2;

use super::swf_rename::{
    IdentifierRenameMode, Renamer, is_valid_avm2_name, is_valid_ns_part_text,
    is_valid_package_name_text,
};
use super::{FOO_CHARACTERS, FOO_JOIN_CHARACTERS};

/// Default random-word size (Java
/// `DEFAULT_FOO_SIZE`, `AVM2Deobfuscation.java:42`).
const DEFAULT_FOO_SIZE: i32 = 10;

impl Renamer {
    /// Deterministic `java.util.Random` next-int
    /// (48-bit LCG).
    fn next_rand(&mut self, bound: i32) -> i32 {
        self.rng_state =
            (self.rng_state.wrapping_mul(0x5DEE_CE66D).wrapping_add(0xB)) & ((1u64 << 48) - 1);
        let bits = self.rng_state >> 17;
        i32::try_from(bits % u64::try_from(bound).unwrap_or(1)).unwrap_or(0)
    }

    /// Deterministic `fooString` (Java
    /// `IdentifiersDeobfuscation.java:318-335`).
    fn foo_word(&mut self, first_uppercase: bool, rnd_size: i32) -> String {
        let len = usize::try_from(3 + self.next_rand(rnd_size - 3)).unwrap_or(3);
        let consonants: Vec<char> = FOO_CHARACTERS.chars().collect();
        let vowels: Vec<char> = FOO_JOIN_CHARACTERS.chars().collect();
        let mut ret = String::with_capacity(len);
        for i in 0..len {
            let pool = if i % 2 == 0 { &consonants } else { &vowels };
            let bound = i32::try_from(pool.len()).unwrap_or(1);
            let pick = usize::try_from(self.next_rand(bound)).unwrap_or(0);
            let mut c = pool.get(pick).copied().unwrap_or('b');
            if i == 0 && first_uppercase {
                c = c.to_uppercase().next().unwrap_or(c);
            }
            ret.push(c);
        }
        ret
    }

    /// Fresh replacement (Java `fooString`,
    /// `AVM2Deobfuscation.java:161-188`): heuristic
    /// hint first in layer 2, else the mode
    /// generator; retries until collision-free.
    pub(super) fn fresh_name(
        &mut self,
        original: &str,
        first_uppercase: bool,
        usage_type: &str,
    ) -> String {
        if self.mode == IdentifierRenameMode::Heuristic
            && let Some(hint) = self.hints.get(original).cloned()
            && !self.taken.contains(&hint)
            && !is_reserved_word2(&hint)
        {
            self.taken.insert(hint.clone());
            return hint;
        }
        let mut rnd_size = DEFAULT_FOO_SIZE;
        loop {
            let candidate = match self.mode.rename_type() {
                RenameType::TypeNumber => {
                    let base_hint = if self.mode == IdentifierRenameMode::Heuristic {
                        self.hints.get(original).cloned()
                    } else {
                        None
                    };
                    let generated = get_next_id(usage_type, &mut self.type_counts, true);
                    match base_hint {
                        Some(hint) => {
                            let n = self.type_counts.get(usage_type).copied().unwrap_or(1);
                            format!("{hint}_{n}")
                        }
                        None => generated,
                    }
                }
                RenameType::RandomWord => self.foo_word(first_uppercase, rnd_size),
            };
            if !self.taken.contains(&candidate) && !is_reserved_word2(&candidate) {
                self.taken.insert(candidate.clone());
                return candidate;
            }
            rnd_size += 1;
        }
    }

    /// Renames one plain name (symbol/place/package
    /// parts); valid names pass through.
    pub(super) fn rename_plain(
        &mut self,
        text: &str,
        first_uppercase: bool,
        usage_type: &str,
    ) -> String {
        if text.is_empty() || is_valid_avm2_name(text) {
            return text.to_string();
        }
        if let Some(existing) = self.names.get(text) {
            return existing.clone();
        }
        let replacement = self.fresh_name(text, first_uppercase, usage_type);
        self.record(text, &replacement);
        replacement
    }

    /// Renames `pkg.Class` part by part (Java
    /// `deobfuscateNameWithPackage`,
    /// `IdentifiersDeobfuscation.java:417-467`).
    pub(super) fn rename_qualified(&mut self, qualified: &str) -> String {
        let (pkg, class) = match qualified.rsplit_once('.') {
            Some((pkg, class)) if !pkg.is_empty() => (pkg, class),
            _ => ("", qualified),
        };
        let new_pkg = if pkg.is_empty() {
            String::new()
        } else {
            pkg.split('.')
                .map(|part| self.rename_plain(part, false, "package"))
                .collect::<Vec<_>>()
                .join(".")
        };
        let new_class = self.rename_plain(class, true, "class");
        if new_pkg.is_empty() {
            new_class
        } else {
            format!("{new_pkg}.{new_class}")
        }
    }
}

/// Pool string at `index` (empty for 0/range).
pub(super) fn pool_string(abc: &Abc, index: u32) -> String {
    if index == 0 {
        return String::new();
    }
    abc.pool
        .strings
        .get(usize::try_from(index).unwrap_or(usize::MAX))
        .map_or_else(String::new, |bytes| utf8_decode(bytes))
}

/// Appends a string (Java `addString`, no dedupe).
pub(super) fn append_pool_string(abc: &mut Abc, text: &str) -> u32 {
    abc.pool.strings.push(text.as_bytes().to_vec());
    u32::try_from(abc.pool.strings.len() - 1).unwrap_or(u32::MAX)
}

/// First matching index or appended (Java
/// `getStringId(text, true)`).
pub(super) fn string_id_or_add(abc: &mut Abc, text: &str) -> u32 {
    for (index, bytes) in abc.pool.strings.iter().enumerate().skip(1) {
        if utf8_decode(bytes) == text {
            return u32::try_from(index).unwrap_or(u32::MAX);
        }
    }
    append_pool_string(abc, text)
}

/// Multiname name index (0 when none).
pub(super) fn mn_name_index(mn: &Multiname) -> u32 {
    match mn {
        Multiname::QName { name, .. }
        | Multiname::QNameA { name, .. }
        | Multiname::RTQName { name }
        | Multiname::RTQNameA { name }
        | Multiname::Multiname { name, .. }
        | Multiname::MultinameA { name, .. }
        | Multiname::TypeName { name, .. } => *name,
        Multiname::RTQNameL
        | Multiname::RTQNameLA
        | Multiname::MultinameL { .. }
        | Multiname::MultinameLA { .. } => 0,
    }
}

/// Multiname namespace index (QName kinds only).
pub(super) fn mn_ns_index(mn: &Multiname) -> u32 {
    match mn {
        Multiname::QName { ns, .. } | Multiname::QNameA { ns, .. } => *ns,
        _ => 0,
    }
}

/// Sets a multiname's name index.
pub(super) fn set_mn_name_index(mn: &mut Multiname, value: u32) {
    match mn {
        Multiname::QName { name, .. }
        | Multiname::QNameA { name, .. }
        | Multiname::RTQName { name }
        | Multiname::RTQNameA { name }
        | Multiname::Multiname { name, .. }
        | Multiname::MultinameA { name, .. }
        | Multiname::TypeName { name, .. } => *name = value,
        Multiname::RTQNameL
        | Multiname::RTQNameLA
        | Multiname::MultinameL { .. }
        | Multiname::MultinameLA { .. } => {}
    }
}

/// `deobfuscateName` on one pool index (Java
/// :302-326): valid -> unchanged; mapped ->
/// replacement index; new -> generated, with the
/// original preserved at a fresh index when it
/// is also used as a literal or namespace string.
pub(super) fn rename_pool_name(
    renamer: &mut Renamer,
    abc: &mut Abc,
    str_index: u32,
    first_uppercase: bool,
    usage_types: &mut HashMap<u32, String>,
    string_usages: &HashSet<u32>,
    namespace_usages: &HashSet<u32>,
) -> u32 {
    if str_index == 0 {
        return 0;
    }
    let text = pool_string(abc, str_index);
    if is_valid_avm2_name(&text) {
        return str_index;
    }
    if let Some(replacement) = renamer.names.get(&text).cloned() {
        return string_id_or_add(abc, &replacement);
    }
    let usage_type = usage_types
        .get(&str_index)
        .cloned()
        .filter(|usage| !usage.is_empty())
        .unwrap_or_else(|| "name".to_string());
    let replacement = renamer.fresh_name(&text, first_uppercase, &usage_type);
    renamer.record(&text, &replacement);
    let target = if string_usages.contains(&str_index) || namespace_usages.contains(&str_index) {
        let appended = append_pool_string(abc, &text);
        if let Some(usage) = usage_types.get(&str_index).cloned() {
            usage_types.insert(appended, usage);
        }
        appended
    } else {
        str_index
    };
    if let Some(entry) = abc
        .pool
        .strings
        .get_mut(usize::try_from(target).unwrap_or(usize::MAX))
    {
        *entry = replacement.as_bytes().to_vec();
    }
    target
}

/// `deobfuscatePackageName` on one pool index
/// (Java :217-246): invalid parts renamed through
/// the same map; literal-preserved like names.
pub(super) fn rename_pool_package(
    renamer: &mut Renamer,
    abc: &mut Abc,
    str_index: u32,
    string_usages: &HashSet<u32>,
) -> u32 {
    if str_index == 0 {
        return 0;
    }
    let text = pool_string(abc, str_index);
    if is_valid_package_name_text(&text) {
        return str_index;
    }
    if let Some(replacement) = renamer.names.get(&text).cloned() {
        return string_id_or_add(abc, &replacement);
    }
    let joined = text
        .split('.')
        .map(|part| {
            if is_valid_ns_part_text(part) {
                part.to_string()
            } else {
                renamer.rename_plain(part, false, "package")
            }
        })
        .collect::<Vec<_>>()
        .join(".");
    renamer.record(&text, &joined);
    if string_usages.contains(&str_index) {
        append_pool_string(abc, &joined)
    } else {
        if let Some(entry) = abc
            .pool
            .strings
            .get_mut(usize::try_from(str_index).unwrap_or(usize::MAX))
        {
            *entry = joined.as_bytes().to_vec();
        }
        str_index
    }
}
