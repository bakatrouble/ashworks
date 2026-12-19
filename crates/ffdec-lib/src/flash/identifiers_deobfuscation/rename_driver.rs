// SPDX-License-Identifier: LGPL-3.0-or-later
//! SWF-wide driver (Java
//! `SWF.deobfuscateAS3Identifiers`,
//! `flash/SWF.java:4295-4346`): ABC passes in tag
//! order, then SymbolClass names (:4326-4337),
//! then place-object instance/class names
//! (:4338). The second Java ABC pass
//! (`doClasses=false`) is a no-op upstream
//! (`ABC.java:809-811`) and is not repeated.

use std::collections::HashSet;

use crate::flash::helpers::utf8_helper::utf8_decode;
use crate::flash::swf::Swf;
use crate::flash::tags::base::place_object_type_tag::PlaceObjectTypeTag;
use crate::flash::tags::resolved_tag::ResolvedTag;

use super::abc_rename::rename_abc;
use super::swf_rename::{RenameReport, Renamer};

/// SymbolClass / ExportAssets names (Java
/// :4326-4337), recursing into sprites.
fn rename_symbol_tags(renamer: &mut Renamer, tags: &mut [ResolvedTag]) {
    for tag in tags {
        match tag {
            ResolvedTag::SymbolClass(symbol) => {
                for name in &mut symbol.names {
                    *name = renamer.rename_qualified(name);
                }
            }
            ResolvedTag::ExportAssets(export) => {
                for name in &mut export.names {
                    *name = renamer.rename_qualified(name);
                }
            }
            ResolvedTag::DefineSprite(sprite) => {
                rename_symbol_tags(renamer, &mut sprite.sub_tags);
            }
            _ => {}
        }
    }
}

/// Place-object instance/class names (Java
/// `deobfuscateInstanceNames`, :4338).
fn rename_place_tags(renamer: &mut Renamer, tags: &mut [ResolvedTag]) {
    fn one<T: PlaceObjectTypeTag>(renamer: &mut Renamer, place: &mut T) {
        if let Some(instance) = place.get_instance_name().map(str::to_string) {
            let updated = renamer.rename_plain(&instance, false, "instance");
            if updated != instance {
                place.set_instance_name(Some(updated));
            }
        }
        if let Some(class) = place.get_class_name().map(str::to_string) {
            let updated = renamer.rename_qualified(&class);
            if updated != class {
                place.set_class_name(Some(updated));
            }
        }
    }
    for tag in tags {
        match tag {
            ResolvedTag::DefineSprite(sprite) => {
                rename_place_tags(renamer, &mut sprite.sub_tags);
            }
            ResolvedTag::PlaceObject(place) => one(renamer, place),
            ResolvedTag::PlaceObject2(place) => one(renamer, place),
            ResolvedTag::PlaceObject3(place) => one(renamer, place),
            ResolvedTag::PlaceObject4(place) => one(renamer, place),
            _ => {}
        }
    }
}

/// Every pre-existing identifier-ish string
/// (collision set for generated names).
fn collect_existing_strings(tags: &[ResolvedTag], out: &mut HashSet<String>) {
    for tag in tags {
        match tag {
            ResolvedTag::DoAbc(abc_tag) => {
                if let Some(abc) = &abc_tag.abc {
                    for bytes in abc.pool.strings.iter().skip(1) {
                        out.insert(utf8_decode(bytes));
                    }
                }
            }
            ResolvedTag::DoAbc2(abc_tag) => {
                if let Some(abc) = &abc_tag.abc {
                    for bytes in abc.pool.strings.iter().skip(1) {
                        out.insert(utf8_decode(bytes));
                    }
                }
            }
            ResolvedTag::SymbolClass(symbol) => {
                out.extend(symbol.names.iter().cloned());
            }
            ResolvedTag::ExportAssets(export) => {
                out.extend(export.names.iter().cloned());
            }
            ResolvedTag::DefineSprite(sprite) => {
                collect_existing_strings(&sprite.sub_tags, out);
            }
            ResolvedTag::PlaceObject(place) => collect_place(place, out),
            ResolvedTag::PlaceObject2(place) => collect_place(place, out),
            ResolvedTag::PlaceObject3(place) => collect_place(place, out),
            ResolvedTag::PlaceObject4(place) => collect_place(place, out),
            _ => {}
        }
    }
}

/// One place tag's names into the collision set.
fn collect_place<T: PlaceObjectTypeTag>(place: &T, out: &mut HashSet<String>) {
    if let Some(name) = place.get_instance_name() {
        out.insert(name.to_string());
    }
    if let Some(name) = place.get_class_name() {
        out.insert(name.to_string());
    }
}

/// Driver entry (called by
/// `super::swf_rename::rename_swf_identifiers`).
pub(super) fn rename(renamer: &mut Renamer, swf: &mut Swf) -> RenameReport {
    collect_existing_strings(&swf.tags, &mut renamer.taken);
    for tag in &mut swf.tags {
        let abc = match tag {
            ResolvedTag::DoAbc(abc_tag) => abc_tag.abc.as_mut(),
            ResolvedTag::DoAbc2(abc_tag) => abc_tag.abc.as_mut(),
            _ => None,
        };
        if let Some(abc) = abc {
            rename_abc(renamer, abc);
        }
    }
    rename_symbol_tags(renamer, &mut swf.tags);
    // Character tags cache class/export names at
    // load (SWF.java:2817/2852 assignments); refresh
    // them from the renamed symbol tags so embed
    // stems and class lookups stay consistent.
    swf.assign_export_names_to_symbols();
    swf.assign_classes_to_symbols();
    rename_place_tags(renamer, &mut swf.tags);
    RenameReport {
        mappings: std::mem::take(&mut renamer.report),
    }
}
