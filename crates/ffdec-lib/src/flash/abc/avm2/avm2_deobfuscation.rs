// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.AVM2Deobfuscation`
//! (SWF-scoped AS3 identifier renaming over the
//! constant pool, :37-327).
//!
//! The pool mutations go through the
//! `Avm2ConstantPool` overlay (`set_string` /
//! `add_string` / `get_string_id`), so renames read
//! back through the adapter; the Java pipeline
//! driver (`SWF.deobfuscateIdentifiers` /
//! `ABC.deobfuscateIdentifiers`, which builds the
//! usage maps) has no port consumer yet and remains
//! the recorded seam (census row).
//!
//! Configuration stand-ins at shipped defaults:
//! `autoDeobfuscateIdentifiers` false
//! (Configuration.java:1181).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::rename_type::RenameType;
use crate::flash::helpers::get_next_id;
use crate::flash::identifiers_deobfuscation::auto_deobfuscate_identifiers;
use crate::flash::identifiers_deobfuscation::print::foo_string;
use crate::flash::identifiers_deobfuscation::rename::NamesMap;
use crate::flash::identifiers_deobfuscation::valid::is_reserved_word2;
use crate::flash::swf::Swf;
use crate::graph::dotted_chain::DottedChain;

/// Default random-word size (Java
/// `DEFAULT_FOO_SIZE`, AVM2Deobfuscation.java:42).
const DEFAULT_FOO_SIZE: i32 = 10;

/// Valid first characters of a name (Java
/// `VALID_FIRST_CHARACTERS`, :47).
pub const VALID_FIRST_CHARACTERS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_$";
/// Valid next characters of a name (Java
/// `VALID_NEXT_CHARACTERS`, :52).
pub const VALID_NEXT_CHARACTERS: &str =
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_$0123456789";
/// Valid namespace characters added on top of the
/// name characters (Java `VALID_NS_CHARACTERS`, :57).
pub const VALID_NS_CHARACTERS: &str = ".:";

fn is_first_char(c: char) -> bool {
    VALID_FIRST_CHARACTERS.contains(c)
}

fn is_next_char(c: char) -> bool {
    VALID_NEXT_CHARACTERS.contains(c)
}

fn has_safe_prefix(text: &str) -> bool {
    use crate::flash::identifiers_deobfuscation::{
        SAFE_CLASS_PREFIX, SAFE_PACKAGE_PREFIX, SAFE_STRING_PREFIX,
    };
    text.starts_with(SAFE_STRING_PREFIX)
        || text.starts_with(SAFE_PACKAGE_PREFIX)
        || text.starts_with(SAFE_CLASS_PREFIX)
}

fn contains_safe_prefix(text: &str) -> bool {
    use crate::flash::identifiers_deobfuscation::{
        SAFE_CLASS_PREFIX, SAFE_PACKAGE_PREFIX, SAFE_STRING_PREFIX,
    };
    text.contains(SAFE_STRING_PREFIX)
        || text.contains(SAFE_PACKAGE_PREFIX)
        || text.contains(SAFE_CLASS_PREFIX)
}

/// SWF-scoped AS3 identifier renamer (Java
/// `AVM2Deobfuscation`).
pub struct Avm2Deobfuscation {
    swf: Rc<Swf>,
    constants: Avm2ConstantPool,
    usage_types_count: HashMap<String, i32>,
}

/// Arguments for [`deobfuscate_name`].
pub struct DeobfuscateNameArgs<'a1, 'a2, 'a3, 'a4> {
    pub string_usage_types: &'a1 mut HashMap<i32, String>,
    pub string_usages: &'a2 HashSet<i32>,
    pub namespace_usages: &'a3 HashSet<i32>,
    pub names_map: &'a4 mut NamesMap,
    pub str_index: i32,
    pub first_uppercase: bool,
    pub rename_type: RenameType,
}

impl Avm2Deobfuscation {
    /// Constructs the renamer (Java constructor, :90).
    #[must_use]
    pub fn new(swf: Rc<Swf>, constants: Avm2ConstantPool) -> Self {
        Self {
            swf,
            constants,
            usage_types_count: HashMap::new(),
        }
    }

    /// Flash proxy namespace chain (Java static
    /// `FLASH_PROXY`, :77).
    #[must_use]
    pub fn flash_proxy() -> DottedChain {
        DottedChain::from_parts(&["flash", "utils", "flash_proxy"])
    }

    /// Built-in namespace chain (Java static
    /// `BUILTIN`, :82).
    #[must_use]
    pub fn builtin() -> DottedChain {
        DottedChain::from_parts(&["-"])
    }

    /// Whether the string is a valid namespace
    /// part (Java `isValidNSPart`, :101).
    #[must_use]
    pub fn is_valid_ns_part(&self, text: &str) -> bool {
        if is_reserved_word2(text) {
            return false;
        }
        if auto_deobfuscate_identifiers() && contains_safe_prefix(text) {
            return false;
        }
        if text.chars().any(|c| (c as u32) > 127) {
            return false;
        }
        if text.is_empty() {
            return true;
        }
        // Pattern ([FIRST][FIRST+NEXT+NS]*)*:
        // empty matches; otherwise the first char
        // must be a first char and every char must
        // be in the union of the classes.
        let mut chars = text.chars();
        let first_ok = chars.next().is_some_and(is_first_char);
        first_ok
            && text
                .chars()
                .all(|c| is_first_char(c) || is_next_char(c) || VALID_NS_CHARACTERS.contains(c))
    }

    /// Built-in namespace for a namespace URI
    /// (Java `builtInNs`, :137).
    #[must_use]
    pub fn built_in_ns(&self, ns: Option<&str>) -> Option<DottedChain> {
        match ns {
            Some("http://www.adobe.com/2006/actionscript/flash/proxy") => Some(Self::flash_proxy()),
            Some("http://adobe.com/AS3/2006/builtin") => Some(Self::builtin()),
            _ => None,
        }
    }

    /// Whether the string at the index is a valid
    /// package name (Java `isValidPackageName`, :196).
    #[must_use]
    pub fn is_valid_package_name(&self, str_index: i32) -> bool {
        if str_index <= 0 {
            return true;
        }
        let text = self.constants.get_string(str_index);
        if self.built_in_ns(Some(&text)).is_some() {
            return true;
        }
        self.is_valid_ns_part(&text)
    }

    /// Whether the string at the index is a valid
    /// name (Java `isValidName`, :254).
    #[must_use]
    pub fn is_valid_name(&self, str_index: i32) -> bool {
        if str_index <= 0 {
            return true;
        }
        let text = self.constants.get_string(str_index);
        if auto_deobfuscate_identifiers() && has_safe_prefix(&text) {
            return false;
        }
        if is_reserved_word2(&text) {
            return false;
        }
        if text.chars().any(|c| (c as u32) > 127) {
            return false;
        }
        let mut chars = text.chars();
        match chars.next() {
            Some(first) if is_first_char(first) => {}
            _ => return false,
        }
        chars.all(is_next_char)
    }

    /// Generated replacement name (Java private
    /// `fooString`, :161).
    fn foo_string(
        &mut self,
        deobfuscated: &mut NamesMap,
        orig: &str,
        first_uppercase: bool,
        usage_type: Option<&str>,
        rename_type: RenameType,
        auto_add: bool,
    ) -> String {
        let usage_type = usage_type.unwrap_or("name");
        let mut ret: String;
        let mut rnd_size = DEFAULT_FOO_SIZE;
        loop {
            let mut found = false;
            match rename_type {
                RenameType::TypeNumber => {
                    ret = get_next_id(usage_type, &mut self.usage_types_count, true);
                }
                RenameType::RandomWord => {
                    ret = foo_string(first_uppercase, rnd_size);
                }
            }
            if self.swf.as3_string_constant_exists(&ret)
                || is_reserved_word2(&ret)
                || deobfuscated
                    .values()
                    .any(|value| value == &DottedChain::parse_no_suffix(Some(&ret)))
            {
                found = true;
                rnd_size += 1;
            }
            if !found {
                break;
            }
        }
        if auto_add {
            deobfuscated.insert(
                DottedChain::parse_no_suffix(Some(orig)),
                DottedChain::parse_no_suffix(Some(&ret)),
            );
        }
        ret
    }

    /// Deobfuscates a package name (Java
    /// `deobfuscatePackageName`, :217); returns the
    /// effective string index.
    pub fn deobfuscate_package_name(
        &mut self,
        string_usage_types: &mut HashMap<i32, String>,
        string_usages: &HashSet<i32>,
        names_map: &mut NamesMap,
        str_index: i32,
        rename_type: RenameType,
    ) -> i32 {
        let _ = string_usage_types;
        if self.is_valid_package_name(str_index) {
            return str_index;
        }
        let text = self.constants.get_string(str_index);
        let chain = DottedChain::parse_with_suffix(Some(&text));
        if let Some(new_name) = names_map.get(&chain) {
            return self
                .constants
                .get_string_id(&new_name.to_raw_string(), true);
        }
        let mut ret: Vec<String> = Vec::with_capacity(chain.len());
        for part in chain.parts() {
            if self.is_valid_ns_part(&part.name) {
                ret.push(part.name.clone());
            } else {
                let replacement = self.foo_string(
                    names_map,
                    &part.name,
                    false,
                    Some("package"),
                    rename_type,
                    true,
                );
                ret.push(replacement);
            }
        }
        let new_name = DottedChain::from_string_parts(&ret);
        names_map.insert(chain, new_name.clone());
        if string_usages.contains(&str_index) {
            self.constants.add_string(&new_name.to_raw_string())
        } else {
            self.constants
                .set_string(str_index, &new_name.to_raw_string());
            str_index
        }
    }

    /// Deobfuscates a name (Java `deobfuscateName`,
    /// :302); returns the effective string index.
    #[must_use]
    pub fn deobfuscate_name(&mut self, args: DeobfuscateNameArgs<'_, '_, '_, '_>) -> i32 {
        let DeobfuscateNameArgs {
            string_usage_types,
            string_usages,
            namespace_usages,
            names_map,
            mut str_index,
            first_uppercase,
            rename_type,
        } = args;
        if self.is_valid_name(str_index) {
            return str_index;
        }
        let text = self.constants.get_string(str_index);
        let chain = DottedChain::parse_no_suffix(Some(&text));
        if let Some(new_name) = names_map.get(&chain) {
            return self
                .constants
                .get_string_id(&new_name.to_raw_string(), true);
        }
        let usage_type = string_usage_types.get(&str_index).cloned();
        let replacement = self.foo_string(
            names_map,
            &text,
            first_uppercase,
            usage_type.as_deref(),
            rename_type,
            false,
        );
        let new_name = DottedChain::parse_no_suffix(Some(&replacement));
        if string_usages.contains(&str_index) || namespace_usages.contains(&str_index) {
            let usage = string_usage_types
                .get(&str_index)
                .cloned()
                .unwrap_or_default();
            str_index = self.constants.add_string(&text);
            string_usage_types.insert(str_index, usage);
        }
        self.constants
            .set_string(str_index, &new_name.to_raw_string());
        names_map.entry(chain).or_insert_with(|| {
            let current = self.constants.get_string(str_index);
            DottedChain::parse_no_suffix(Some(&current))
        });
        str_index
    }
}
