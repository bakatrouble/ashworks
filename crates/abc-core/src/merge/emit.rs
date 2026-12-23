//! Merged-file emitter: pool, methods, metadata, classes, scripts,
//! bodies (concatenated per file, indices remapped).

use crate::reader::Writer;

use super::MergeError;
use super::intern::Merger;
use super::lookup::{lookup_pool, merger_lookup_value};
use super::parse::CpKind;
use super::pool::{merged_count, write_count};
use super::remap::remap_code;
use super::{METHOD_HAS_OPTIONAL, METHOD_HAS_PARAM_NAMES, TRAIT_FLAG_METADATA};
use crate::model::Trait as TraitRec;

fn emit_pool(w: &mut Writer, merger: &Merger<'_>) {
    w.write_u30(merged_count(&merger.pool.ints) as u32);
    for v in merger.pool.ints.iter().skip(1) {
        w.write_int(*v);
    }
    w.write_u30(merged_count(&merger.pool.uints) as u32);
    for v in merger.pool.uints.iter().skip(1) {
        w.write_u30(*v);
    }
    w.write_u30(merged_count(&merger.pool.doubles) as u32);
    for v in merger.pool.doubles.iter().skip(1) {
        w.write_double_bits(*v);
    }
    let has_decimal = merger.pool.decimals.len() > 1;
    if has_decimal {
        w.write_u30(merger.pool.decimals.len() as u32);
        for d in merger.pool.decimals.iter().skip(1) {
            w.write_bytes(d);
        }
    } else if merger.files.iter().any(|f| f.pool.decimals.is_some()) {
        // `minor >= 17` inputs with an (empty) decimal section keep the
        // section slot so the layout still parses under the old rule.
        w.write_u30(0);
    }
    w.write_u30(merged_count(&merger.pool.strings) as u32);
    for s in merger.pool.strings.iter().skip(1) {
        w.write_u30(s.len() as u32);
        w.write_bytes(s);
    }
    w.write_u30(merged_count(&merger.pool.namespaces) as u32);
    for (kind, name) in merger.pool.namespaces.iter().skip(1) {
        w.write_u8(*kind);
        w.write_u30(*name);
    }
    w.write_u30(merged_count(&merger.pool.nssets) as u32);
    for set in merger.pool.nssets.iter().skip(1) {
        w.write_u30(set.len() as u32);
        for ns in set {
            w.write_u30(*ns);
        }
    }
    w.write_u30(merged_count(&merger.pool.multinames) as u32);
    for mn in merger.pool.multinames.iter().skip(1) {
        mn.encode_for_merge(w);
    }
}

fn emit_trait(
    w: &mut Writer,
    merger: &Merger<'_>,
    file: usize,
    t: &TraitRec,
    method_base: u32,
    class_base: u32,
) -> Result<(), MergeError> {
    let name = lookup_pool(merger, file, t.name.raw(), CpKind::Mn)?;
    w.write_u30(name);
    // Trimmed metadata first (decides whether the flag survives).
    let new_metadata: Option<Vec<u32>> = match &t.metadata {
        None => None,
        Some(list) => {
            let kept: Vec<u32> = list
                .iter()
                .filter_map(|old| merger.meta_map[file].get(old.get()).copied().flatten())
                .collect();
            if kept.is_empty() { None } else { Some(kept) }
        }
    };
    let mut kind = t.kind;
    if (kind >> 4) & TRAIT_FLAG_METADATA != 0 && new_metadata.is_none() {
        kind &= !(TRAIT_FLAG_METADATA << 4);
    }
    w.write_u8(kind);
    match t.kind & 0x0f {
        0x00 | 0x06 => {
            w.write_u30(t.slot_or_disp);
            let ty = lookup_pool(merger, file, t.target, CpKind::Mn)?;
            w.write_u30(ty);
            // `Encoder.slotTrait`: false/true/null/0 (and zero) pass
            // through; the kind byte is only present for non-zero values.
            let new_value = merger_lookup_value(merger, file, t.value.index, t.value.kind)?;
            w.write_u30(new_value);
            if new_value != 0 {
                w.write_u8(t.value.kind);
            }
        }
        0x01 | 0x02 | 0x03 | 0x05 => {
            w.write_u30(t.slot_or_disp);
            w.write_u30(method_base + t.target);
        }
        0x04 => {
            w.write_u30(t.slot_or_disp);
            w.write_u30(class_base + t.target);
        }
        tag => return Err(MergeError::Decode(format!("bad trait tag {tag}"))),
    }
    if (kind >> 4) & TRAIT_FLAG_METADATA != 0 {
        let list = new_metadata.unwrap_or_default();
        w.write_u30(list.len() as u32);
        for m in list {
            w.write_u30(m);
        }
    }
    Ok(())
}

fn emit_methods(w: &mut Writer, merger: &Merger<'_>) -> Result<(), MergeError> {
    let total_methods: usize = merger.files.iter().map(|f| f.methods.len()).sum();
    write_count(w, total_methods)?;
    for file in 0..merger.files.len() {
        for m in 0..merger.files[file].methods.len() {
            let method = merger.files[file].methods[m].clone();
            write_count(w, method.params.len())?;
            let ret = lookup_pool(merger, file, method.return_type.raw(), CpKind::Mn)?;
            w.write_u30(ret);
            for p in method.params.clone() {
                let new_p = lookup_pool(merger, file, p.raw(), CpKind::Mn)?;
                w.write_u30(new_p);
            }
            if merger.debug {
                let name = lookup_pool(merger, file, method.name.raw(), CpKind::Str)?;
                w.write_u30(name);
            } else {
                w.write_u30(0);
            }
            let mut flags = method.flags;
            if !merger.debug {
                flags &= !METHOD_HAS_PARAM_NAMES;
            }
            w.write_u8(flags);
            if flags & METHOD_HAS_OPTIONAL != 0 {
                write_count(w, method.optional.len())?;
                for value_ref in method.optional {
                    let new_value =
                        merger_lookup_value(merger, file, value_ref.index, value_ref.kind)?;
                    w.write_u30(new_value);
                    w.write_u8(value_ref.kind);
                }
            }
            if flags & METHOD_HAS_PARAM_NAMES != 0 {
                // NB: Java writes the *return type's* string here
                // (quirk, mirrored); see the intern pass.
                let ret_str =
                    lookup_pool(merger, file, method.return_type.raw(), CpKind::Str).unwrap_or(0);
                for _ in 0..method.param_names.len() {
                    w.write_u30(ret_str);
                }
            }
        }
    }
    Ok(())
}

fn emit_metadata(w: &mut Writer, merger: &Merger<'_>) -> Result<(), MergeError> {
    write_count(w, merger.kept_metadata.len())?;
    for meta in merger.kept_metadata.clone() {
        w.write_u30(meta.name);
        write_count(w, meta.keys.len())?;
        for k in meta.keys {
            w.write_u30(k);
        }
        for v in meta.values {
            w.write_u30(v);
        }
    }
    Ok(())
}

fn emit_classes(w: &mut Writer, merger: &Merger<'_>) -> Result<(), MergeError> {
    let total_classes: usize = merger.files.iter().map(|f| f.instances.len()).sum();
    write_count(w, total_classes)?;
    for file in 0..merger.files.len() {
        for inst in 0..merger.files[file].instances.len() {
            let instance = merger.files[file].instances[inst].clone();
            let name = lookup_pool(merger, file, instance.name.raw(), CpKind::Mn)?;
            w.write_u30(name);
            let super_name = lookup_pool(merger, file, instance.super_name.raw(), CpKind::Mn)?;
            w.write_u30(super_name);
            w.write_u8(instance.flags);
            if instance.has_protected_ns {
                let ns = lookup_pool(merger, file, instance.protected_ns.raw(), CpKind::Ns)?;
                w.write_u30(ns);
            }
            write_count(w, instance.interfaces.len())?;
            for i in instance.interfaces {
                let new_i = lookup_pool(merger, file, i.raw(), CpKind::Mn)?;
                w.write_u30(new_i);
            }
            w.write_u30(merger.method_base[file] + instance.init_method.raw());
            write_count(w, instance.traits.len())?;
            for t in instance.traits {
                emit_trait(
                    w,
                    merger,
                    file,
                    &t,
                    merger.method_base[file],
                    merger.class_base[file],
                )?;
            }
        }
    }
    for file in 0..merger.files.len() {
        for class in 0..merger.files[file].classes.len() {
            let record = merger.files[file].classes[class].clone();
            w.write_u30(merger.method_base[file] + record.init_method.raw());
            write_count(w, record.traits.len())?;
            for t in record.traits {
                emit_trait(
                    w,
                    merger,
                    file,
                    &t,
                    merger.method_base[file],
                    merger.class_base[file],
                )?;
            }
        }
    }
    Ok(())
}

fn emit_scripts(w: &mut Writer, merger: &Merger<'_>) -> Result<(), MergeError> {
    let total_scripts: usize = merger.files.iter().map(|f| f.scripts.len()).sum();
    write_count(w, total_scripts)?;
    for (file, source) in merger.files.iter().enumerate() {
        for record in &source.scripts {
            let record = record.clone();
            w.write_u30(merger.method_base[file] + record.init_method.raw());
            write_count(w, record.traits.len())?;
            for t in record.traits {
                emit_trait(
                    w,
                    merger,
                    file,
                    &t,
                    merger.method_base[file],
                    merger.class_base[file],
                )?;
            }
        }
    }
    Ok(())
}

fn emit_bodies(
    w: &mut Writer,
    merger: &mut Merger<'_>,
    minor: u16,
    mut remapped: Option<Vec<Vec<Option<super::RemappedMethodResult>>>>,
) -> Result<(), MergeError> {
    let total_bodies: usize = merger.files.iter().map(|f| f.bodies.len()).sum();
    write_count(w, total_bodies)?;
    for file in 0..merger.files.len() {
        for body in 0..merger.files[file].bodies.len() {
            let record = merger.files[file].bodies[body].clone();
            w.write_u30(merger.method_base[file] + record.method.raw());
            w.write_u30(record.max_stack);
            w.write_u30(record.max_locals);
            w.write_u30(record.init_scope_depth);
            w.write_u30(record.max_scope_depth);
            let (method_base, class_base) = (merger.method_base[file], merger.class_base[file]);
            let (new_code, new_exceptions) =
                match remapped.as_mut().and_then(|files| files[file][body].take()) {
                    Some(result) => result?,
                    None => remap_code(
                        merger,
                        file,
                        &record.code,
                        method_base,
                        class_base,
                        &record.exceptions,
                    )?,
                };
            write_count(w, new_code.len())?;
            w.write_bytes(&new_code);
            write_count(w, new_exceptions.len())?;
            for ex in new_exceptions {
                w.write_u30(ex.from_offset);
                w.write_u30(ex.to_offset);
                w.write_u30(ex.target_offset);
                w.write_u30(ex.type_name.raw());
                if minor != 15 {
                    w.write_u30(ex.variable_name.raw());
                }
            }
            write_count(w, record.traits.len())?;
            for t in record.traits {
                emit_trait(
                    w,
                    merger,
                    file,
                    &t,
                    merger.method_base[file],
                    merger.class_base[file],
                )?;
            }
        }
    }
    Ok(())
}

/// Write the merged pool and all sections (methods, metadata, classes,
/// scripts, bodies) after the header.
pub(crate) fn write_merged(
    w: &mut Writer,
    merger: &mut Merger<'_>,
    minor: u16,
    remapped: Option<Vec<Vec<Option<super::RemappedMethodResult>>>>,
) -> Result<(), MergeError> {
    emit_pool(w, merger);
    emit_methods(w, merger)?;
    emit_metadata(w, merger)?;
    emit_classes(w, merger)?;
    emit_scripts(w, merger)?;
    emit_bodies(w, merger, minor, remapped)?;
    Ok(())
}
