// SPDX-License-Identifier: LGPL-3.0-or-later
//! Renaming passes (Java `deobfuscateName` :588,
//! `deobfuscatePackage` :383,
//! `deobfuscateNameWithPackage` :417,
//! `deobfuscateInstanceNames` :346).

use std::collections::HashMap;

use crate::flash::abc::rename_type::RenameType;
use crate::flash::helpers::get_next_id;
use crate::flash::tags::base::place_object_type_tag::PlaceObjectTypeTag;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::graph::dotted_chain::DottedChain;

use super::print::foo_string;
use super::valid::{is_reserved_word, is_valid_name};
use super::{DEFAULT_FOO_SIZE, IdentifiersDeobfuscation};

/// Renaming map type (Java
/// `HashMap<DottedChain, DottedChain>`).
pub type NamesMap = HashMap<DottedChain, DottedChain>;

/// Arguments for [`deobfuscate_name`].
pub struct DeobfuscateNameArgs<'a1, 'a2, 'a3, 'a4> {
    pub as3: bool,
    pub text: &'a1 str,
    pub first_uppercase: bool,
    pub usage_type: Option<&'a2 str>,
    pub names_map: &'a3 mut NamesMap,
    pub rename_type: RenameType,
    pub selected: Option<&'a4 NamesMap>,
}

impl IdentifiersDeobfuscation {
    /// Deobfuscates one name (Java
    /// `deobfuscateName`, :588): `None` when the
    /// name is already valid (Java `null`).
    #[must_use]
    pub fn deobfuscate_name(
        &mut self,
        args: DeobfuscateNameArgs<'_, '_, '_, '_>,
    ) -> Option<String> {
        let DeobfuscateNameArgs {
            as3,
            text,
            first_uppercase,
            usage_type,
            names_map,
            rename_type,
            selected,
        } = args;
        let usage_type = usage_type.unwrap_or("name");
        let chain = DottedChain::parse_no_suffix(Some(text));
        if let Some(selected_map) = selected
            && let Some(prepicked) = selected_map.get(&chain)
        {
            return Some(prepicked.to_raw_string());
        }
        if is_valid_name(as3, text, &[]) {
            return None;
        }
        if let Some(existing) = names_map.get(&chain) {
            return Some(existing.to_raw_string());
        }
        let mut ret: String;
        let mut found;
        let mut rnd_size = DEFAULT_FOO_SIZE;
        loop {
            found = false;
            match rename_type {
                RenameType::TypeNumber => {
                    ret = get_next_id(usage_type, &mut self.type_counts, true);
                    if self.all_variable_names_str.contains(&ret) {
                        found = true;
                    }
                }
                RenameType::RandomWord => {
                    ret = foo_string(first_uppercase, rnd_size);
                    if self.all_variable_names_str.contains(&ret)
                        || is_reserved_word(&ret, as3)
                        || names_map
                            .values()
                            .any(|value| value == &DottedChain::parse_no_suffix(Some(&ret)))
                    {
                        found = true;
                        rnd_size += 1;
                    }
                }
            }
            if !found {
                break;
            }
        }
        names_map.insert(
            DottedChain::parse_no_suffix(Some(text)),
            DottedChain::parse_no_suffix(Some(&ret)),
        );
        Some(ret)
    }

    /// Deobfuscates a package chain part by part
    /// (Java `deobfuscatePackage`, :383): `None`
    /// when nothing changed (Java `null`).
    pub fn deobfuscate_package(
        &mut self,
        as3: bool,
        pkg: &DottedChain,
        names_map: &mut NamesMap,
        rename_type: RenameType,
        selected: Option<&NamesMap>,
    ) -> Option<DottedChain> {
        if let Some(existing) = names_map.get(pkg) {
            return Some(existing.clone());
        }
        let mut ret: Vec<String> = Vec::with_capacity(pkg.len());
        let mut is_changed = false;
        for part in pkg.parts() {
            let changed = self.deobfuscate_name(DeobfuscateNameArgs {
                as3,
                text: &part.name,
                first_uppercase: false,
                usage_type: Some("package"),
                names_map,
                rename_type,
                selected,
            });
            match changed {
                Some(changed_part) => {
                    ret.push(changed_part);
                    is_changed = true;
                }
                None => ret.push(part.name.clone()),
            }
        }
        if is_changed {
            let chain = DottedChain::from_string_parts(&ret);
            names_map.insert(pkg.clone(), chain.clone());
            return Some(chain);
        }
        None
    }

    /// Deobfuscates a qualified name (Java
    /// `deobfuscateNameWithPackage`, :417):
    /// `None` when nothing changed.
    pub fn deobfuscate_name_with_package(
        &mut self,
        as3: bool,
        name: &str,
        names_map: &mut NamesMap,
        rename_type: RenameType,
        selected: Option<&NamesMap>,
    ) -> Option<String> {
        let name_chain = DottedChain::parse_no_suffix(Some(name));
        let mut pkg = name_chain.get_without_last();
        let mut class_name = name_chain.get_last().to_string();
        let mut changed = false;
        if !pkg.is_empty()
            && !pkg.is_top_level()
            && let Some(changed_pkg) =
                self.deobfuscate_package(as3, &pkg, names_map, rename_type, selected)
        {
            changed = true;
            pkg = changed_pkg;
        }
        if let Some(changed_name) = self.deobfuscate_name(DeobfuscateNameArgs {
            as3,
            text: &class_name,
            first_uppercase: true,
            usage_type: Some("class"),
            names_map,
            rename_type,
            selected,
        }) {
            changed = true;
            class_name = changed_name;
        }
        if !changed {
            return None;
        }
        if pkg.is_empty() || pkg.is_top_level() {
            return Some(class_name);
        }
        Some(format!("{pkg}.{class_name}"))
    }

    /// Deobfuscates instance and class names in a
    /// tag tree (Java `deobfuscateInstanceNames`,
    /// :346), recursing into sprites.
    pub fn deobfuscate_instance_names(
        &mut self,
        as3: bool,
        names_map: &mut NamesMap,
        rename_type: RenameType,
        tags: &mut [ResolvedTag],
        selected: Option<&NamesMap>,
    ) {
        for tag in tags {
            if let ResolvedTag::DefineSprite(sprite) = tag {
                self.deobfuscate_instance_names(
                    as3,
                    names_map,
                    rename_type,
                    &mut sprite.sub_tags,
                    selected,
                );
                continue;
            }
            self.deobfuscate_place(as3, names_map, rename_type, selected, tag);
        }
    }

    /// One place-object body (Java place branch);
    /// `true` when a name changed.
    fn deobfuscate_place_body<P: PlaceObjectTypeTag>(
        &mut self,
        as3: bool,
        names_map: &mut NamesMap,
        rename_type: RenameType,
        selected: Option<&NamesMap>,
        place: &mut P,
    ) -> bool {
        let mut modified = false;
        if let Some(name) = place.get_instance_name().map(str::to_string) {
            let changed = self.deobfuscate_name(DeobfuscateNameArgs {
                as3,
                text: &name,
                first_uppercase: false,
                usage_type: Some("instance"),
                names_map,
                rename_type,
                selected,
            });
            if let Some(changed_name) = changed {
                place.set_instance_name(Some(changed_name));
                modified = true;
            }
        }
        if let Some(class_name) = place.get_class_name().map(str::to_string) {
            let changed = self.deobfuscate_name_with_package(
                as3,
                &class_name,
                names_map,
                rename_type,
                selected,
            );
            if let Some(changed_class) = changed {
                place.set_class_name(Some(changed_class));
                modified = true;
            }
        }
        modified
    }

    /// One place-object tag (Java place branch).
    fn deobfuscate_place(
        &mut self,
        as3: bool,
        names_map: &mut NamesMap,
        rename_type: RenameType,
        selected: Option<&NamesMap>,
        tag: &mut ResolvedTag,
    ) {
        macro_rules! place_body {
            ($place:expr) => {{
                if self.deobfuscate_place_body(as3, names_map, rename_type, selected, $place) {
                    $place.tag.set_modified(true);
                }
            }};
        }
        match tag {
            ResolvedTag::PlaceObject(place) => place_body!(place),
            ResolvedTag::PlaceObject2(place) => place_body!(place),
            ResolvedTag::PlaceObject3(place) => place_body!(place),
            ResolvedTag::PlaceObject4(place) => place_body!(place),
            _ => {}
        }
    }
}
