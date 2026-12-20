// SPDX-License-Identifier: LGPL-3.0-or-later
//! Table merges: metadata, methods, classes, scripts, bodies.
use super::MergeMaps;
use super::poolkeys::{
    idx_class, idx_method, idx_multiname, idx_namespace, idx_string, map_code_operand, map_get,
    map_get_multiname,
};
use super::pools::map_default;
use crate::axis::{ClassIx, MultinameIx};
use crate::cast;
use crate::codec::{decode, encode_model, remap_ops};
use crate::delete::Valve;
use ash_abc_core::operands::PoolDomain;
use swf::avm2::types::{
    AbcFile, Class, Index, Instance, Metadata, MetadataItem, Method, MethodBody, MethodParam,
    Script, Trait, TraitKind,
};

/// Merge one trait's indices (clone + remap; flags/ids copied verbatim).
pub(crate) fn merge_trait(t: &Trait, maps: &MergeMaps) -> Result<Trait, Valve> {
    let name = idx_multiname(maps, t.name.as_u30())?;
    let mut metadata = Vec::with_capacity(t.metadata.len());
    for m in &t.metadata {
        metadata.push(Index::new(map_get(&maps.metadata, "metadata", m.as_u30())?));
    }
    let kind = match &t.kind {
        TraitKind::Slot {
            slot_id,
            type_name,
            value,
        } => TraitKind::Slot {
            slot_id: *slot_id,
            type_name: idx_multiname(maps, type_name.as_u30())?,
            value: value.map(|v| map_default(v, maps)).transpose()?,
        },
        TraitKind::Method { disp_id, method } => TraitKind::Method {
            disp_id: *disp_id,
            method: idx_method(maps, method.as_u30())?,
        },
        TraitKind::Getter { disp_id, method } => TraitKind::Getter {
            disp_id: *disp_id,
            method: idx_method(maps, method.as_u30())?,
        },
        TraitKind::Setter { disp_id, method } => TraitKind::Setter {
            disp_id: *disp_id,
            method: idx_method(maps, method.as_u30())?,
        },
        TraitKind::Class { slot_id, class } => TraitKind::Class {
            slot_id: *slot_id,
            class: idx_class(maps, class.as_u30())?,
        },
        TraitKind::Function { slot_id, function } => TraitKind::Function {
            slot_id: *slot_id,
            function: idx_method(maps, function.as_u30())?,
        },
        TraitKind::Const {
            slot_id,
            type_name,
            value,
        } => TraitKind::Const {
            slot_id: *slot_id,
            type_name: idx_multiname(maps, type_name.as_u30())?,
            value: value.map(|v| map_default(v, maps)).transpose()?,
        },
    };
    Ok(Trait {
        name,
        kind,
        metadata,
        is_final: t.is_final,
        is_override: t.is_override,
    })
}

/// Merge metadata + methods + classes/instances (+traits) + scripts.
/// Bodies come separately (they need the code fixup pass).
/// Returns (added script positions, added class positions).
pub fn merge_tables(
    app: &mut AbcFile,
    fresh: &AbcFile,
    maps: &mut MergeMaps,
) -> Result<(Vec<usize>, Vec<usize>), Valve> {
    merge_metadata(app, fresh, maps)?;
    merge_methods(app, fresh, maps)?;
    let class_first = merge_class_shells(app, fresh, maps);
    merge_class_members(app, fresh, maps, class_first)?;
    let added_scripts = merge_scripts(app, fresh, maps)?;
    let added_classes: Vec<usize> = (class_first as usize..app.classes.len()).collect();
    Ok((added_scripts, added_classes))
}

/// Metadata (append; keys/values via the string [`Remap`]).
pub(crate) fn merge_metadata(
    app: &mut AbcFile,
    fresh: &AbcFile,
    maps: &mut MergeMaps,
) -> Result<(), Valve> {
    for (fi, md) in fresh.metadata.iter().enumerate() {
        let name = idx_string(maps, md.name.as_u30())?;
        let mut items = Vec::with_capacity(md.items.len());
        for it in &md.items {
            items.push(MetadataItem {
                key: idx_string(maps, it.key.as_u30())?,
                value: idx_string(maps, it.value.as_u30())?,
            });
        }
        maps.metadata
            .insert(cast::to_u32(fi), cast::to_u32(app.metadata.len()));
        app.metadata.push(Metadata { name, items });
    }
    Ok(())
}

/// Methods (bodies come later; `body` stays empty here).
pub(crate) fn merge_methods(
    app: &mut AbcFile,
    fresh: &AbcFile,
    maps: &mut MergeMaps,
) -> Result<(), Valve> {
    for (i, m) in fresh.methods.iter().enumerate() {
        let mut params = Vec::with_capacity(m.params.len());
        for p in &m.params {
            params.push(MethodParam {
                name: p.name.map(|n| idx_string(maps, n.as_u30())).transpose()?,
                kind: idx_multiname(maps, p.kind.as_u30())?,
                default_value: p.default_value.map(|v| map_default(v, maps)).transpose()?,
            });
        }
        app.methods.push(Method {
            name: idx_string(maps, m.name.as_u30())?,
            params,
            return_type: idx_multiname(maps, m.return_type.as_u30())?,
            flags: m.flags,
            body: None,
        });
        maps.methods
            .insert(cast::to_u32(i), cast::to_u32(app.methods.len()) - 1);
    }
    Ok(())
}

/// Classes + instances shells first (traits second — some classes depend
/// on other classes). Returns the first app-side class index.
pub(crate) fn merge_class_shells(app: &mut AbcFile, fresh: &AbcFile, maps: &mut MergeMaps) -> u32 {
    let class_first = cast::to_u32(app.classes.len());
    for (c, (_, ii)) in fresh.classes.iter().zip(fresh.instances.iter()).enumerate() {
        app.classes.push(Class {
            init_method: Index::new(0),
            traits: Vec::new(),
        });
        app.instances.push(Instance {
            name: Index::new(0),
            super_name: Index::new(0),
            is_sealed: ii.is_sealed,
            is_final: ii.is_final,
            is_interface: ii.is_interface,
            protected_namespace: None,
            interfaces: Vec::new(),
            init_method: Index::new(0),
            traits: Vec::new(),
        });
        let new_idx = class_first + cast::to_u32(c);
        maps.classes.insert(
            u32::from(ClassIx::from(cast::to_u32(c))),
            u32::from(ClassIx::from(new_idx)),
        );
    }
    class_first
}

/// Class/instance members: init methods, names, interfaces, traits.
pub(crate) fn merge_class_members(
    app: &mut AbcFile,
    fresh: &AbcFile,
    maps: &mut MergeMaps,
    class_first: u32,
) -> Result<(), Valve> {
    for (c, (fci, fii)) in fresh.classes.iter().zip(fresh.instances.iter()).enumerate() {
        let new_idx = (class_first + cast::to_u32(c)) as usize;
        app.classes[new_idx].init_method = idx_method(maps, fci.init_method.as_u30())?;
        let inst = &mut app.instances[new_idx];
        inst.name = idx_multiname(maps, fii.name.as_u30())?;
        inst.super_name = idx_multiname(maps, fii.super_name.as_u30())?;
        inst.init_method = idx_method(maps, fii.init_method.as_u30())?;
        inst.protected_namespace = fii
            .protected_namespace
            .map(|n| idx_namespace(maps, n.as_u30()))
            .transpose()?;
        inst.interfaces = fii
            .interfaces
            .iter()
            .map(|x| idx_multiname(maps, x.as_u30()))
            .collect::<Result<Vec<_>, _>>()?;
        let mut static_traits = Vec::with_capacity(fci.traits.len());
        for t in &fci.traits {
            static_traits.push(merge_trait(t, maps)?);
        }
        let mut instance_traits = Vec::with_capacity(fii.traits.len());
        for t in &fii.traits {
            instance_traits.push(merge_trait(t, maps)?);
        }
        app.classes[new_idx].traits = static_traits;
        app.instances[new_idx].traits = instance_traits;
    }
    Ok(())
}

/// Scripts (appended; the caller moves them back into place). Returns the
/// added script positions.
pub(crate) fn merge_scripts(
    app: &mut AbcFile,
    fresh: &AbcFile,
    maps: &MergeMaps,
) -> Result<Vec<usize>, Valve> {
    let mut added_scripts = Vec::new();
    for s in &fresh.scripts {
        let mut traits = Vec::with_capacity(s.traits.len());
        for t in &s.traits {
            traits.push(merge_trait(t, maps)?);
        }
        app.scripts.push(Script {
            init_method: idx_method(maps, s.init_method.as_u30())?,
            traits,
        });
        added_scripts.push(app.scripts.len() - 1);
    }
    Ok(added_scripts)
}

/// Merge fresh's method bodies: remap method refs, pool indices and class
/// refs with FFDec `setOperands` fixup semantics, remap traits.
pub fn merge_bodies(app: &mut AbcFile, fresh: &AbcFile, maps: &MergeMaps) -> Result<(), Valve> {
    use rayon::prelude::*;
    let minor = app.minor_version;
    // Pure per-body compute in parallel; collected in order so the first
    // valve (if several fail) is still the first body's — then committed
    // serially so body indices match the serial order exactly.
    let merged: Vec<Result<(u32, MethodBody), Valve>> = fresh
        .method_bodies
        .par_iter()
        .map(|fb| merge_one_body(fb, minor, maps))
        .collect();
    for r in merged {
        let (new_method, body) = r?;
        let new_idx = cast::to_u32(app.method_bodies.len());
        app.methods[new_method as usize].body = Some(Index::new(new_idx));
        app.method_bodies.push(body);
    }
    Ok(())
}

/// Pure half of the body merge: remap + fixups + encode one fresh body.
/// No shared mutation; safe to run across bodies in parallel.
pub(crate) fn merge_one_body(
    fb: &MethodBody,
    minor: u16,
    maps: &MergeMaps,
) -> Result<(u32, MethodBody), Valve> {
    let new_method = idx_method(maps, fb.method.as_u30())?.as_u30();
    let mut model = decode(&fb.code, minor);
    // Exception handler types/names are multiname pool refs (0 =
    // catch-all) and must be remapped like every other pool operand.
    // The offsets are fixed up below as widths change (apply_delta);
    // without the remap, handlers catch (or declare) the wrong type —
    // Ruffle rejects the method (e.g. #1014 on a garbage type name).
    let mut exceptions: Vec<swf::avm2::types::Exception> = Vec::with_capacity(fb.exceptions.len());
    for e in &fb.exceptions {
        let remap_mn = |v: u32| -> Result<u32, Valve> {
            if v == 0 {
                Ok(0)
            } else {
                map_get_multiname(&maps.multinames, MultinameIx::from(v)).map(u32::from)
            }
        };
        exceptions.push(swf::avm2::types::Exception {
            from_offset: e.from_offset,
            to_offset: e.to_offset,
            target_offset: e.target_offset,
            type_name: swf::avm2::types::Index::new(remap_mn(e.type_name.as_u30())?),
            variable_name: swf::avm2::types::Index::new(remap_mn(e.variable_name.as_u30())?),
        });
    }
    // Remap pass, in instruction order, one fixup per instruction
    // (mirrors FFDec's per-instruction setOperands call).
    // NOTE: unsupported-pool operands valve even when their value would
    // map to itself — FFDec has no representation for them either.
    let mut valve: Option<Valve> = None;
    remap_ops(&mut model, &mut exceptions, |op, pool, value| {
        if valve.is_some() {
            return None;
        }
        if pool == PoolDomain::Raw {
            return None;
        }
        if pool == PoolDomain::Unsupported {
            // FFDec maps index 0 to 0 in every pool (including the
            // version-gated numeric pools); only nonzero operands
            // would crash it on lookup, so only those bail out.
            if value == 0 {
                return None;
            }
            valve = Some(Valve::UnsupportedOperand { op });
            return None;
        }
        match map_code_operand(maps, pool, value) {
            Ok(mapped) => mapped,
            Err(e) => {
                valve = Some(e);
                None
            }
        }
    });
    if let Some(e) = valve {
        return Err(e);
    }
    let code = encode_model(&model);
    let mut traits = Vec::with_capacity(fb.traits.len());
    for t in &fb.traits {
        traits.push(merge_trait(t, maps)?);
    }
    Ok((
        new_method,
        MethodBody {
            method: Index::new(new_method),
            max_stack: fb.max_stack,
            num_locals: fb.num_locals,
            init_scope_depth: fb.init_scope_depth,
            max_scope_depth: fb.max_scope_depth,
            code,
            exceptions,
            traits,
        },
    ))
}
