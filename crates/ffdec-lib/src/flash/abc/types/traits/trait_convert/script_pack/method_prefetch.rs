// SPDX-License-Identifier: LGPL-3.0-or-later
//! Parallel method-body pre-render for script export (FLEX-275 S3
//! perf work): on the batch pool each class method body converts
//! and renders to text on a worker (graph items stay worker-local,
//! only `String` leaves the worker); the pre-pass and print pass
//! then reuse that text instead of converting/rendering serially.
//! Sequential callers have no render seed and keep the serial path.

use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use abc::structured::{Abc, Trait};
use rayon::prelude::*;

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::flash::abc::types::method_body::{
    convert_method_body_items_with_names, write_method_body_items_full_with_names,
};
use crate::flash::abc::types::method_cache::{MethodCacheKey, MethodRenderSeed};
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::DottedChain;

use super::batch_settings::cached_indexing;

struct WorkerFlags {
    deobfuscation_mode: i32,
    heuristic_local_names: bool,
    this_has_default_to_primitive: bool,
    ignored_instance_methods: HashSet<u32>,
    ignored_instance_traits: HashSet<TraitKey>,
}

impl WorkerFlags {
    fn from_convert_data(cd: &ConvertData) -> Self {
        Self {
            deobfuscation_mode: cd.deobfuscation_mode,
            heuristic_local_names: cd.heuristic_local_names,
            this_has_default_to_primitive: cd.this_has_default_to_primitive,
            ignored_instance_methods: cd.ignored_instance_methods.clone(),
            ignored_instance_traits: cd.ignored_instance_traits.clone(),
        }
    }

    fn make_convert_data(&self) -> ConvertData {
        let mut cd = ConvertData::new();
        cd.deobfuscation_mode = self.deobfuscation_mode;
        cd.heuristic_local_names = self.heuristic_local_names;
        cd.this_has_default_to_primitive = self.this_has_default_to_primitive;
        cd.ignored_instance_methods
            .clone_from(&self.ignored_instance_methods);
        cd.ignored_instance_traits
            .clone_from(&self.ignored_instance_traits);
        cd
    }
}

struct RenderTask {
    key: MethodCacheKey,
    body_index: usize,
    is_static: bool,
    indent: usize,
}

struct Params {
    seed: Arc<MethodRenderSeed>,
    abc_pos: usize,
    flags: WorkerFlags,
    swf_version: i32,
    script_index: i32,
    class_index: i32,
    fqn: Vec<DottedChain>,
    used: HashSet<String>,
}

impl Params {
    fn run(&self, task: &RenderTask, ctx: &RenderCtx) -> Option<(MethodCacheKey, String)> {
        let abc_rc = ctx.abc_rc.as_ref()?;
        let body = abc_rc.bodies.get(task.body_index)?.clone();
        let body_rc = Rc::new(body.clone());
        let mut cd = self.flags.make_convert_data();
        let mut seen = HashSet::new();
        let (items, names) = convert_method_body_items_with_names(
            abc_rc,
            &ctx.indexing,
            &body,
            self.swf_version,
            self.script_index,
            self.class_index,
            &mut cd,
            vec![body_rc.clone()],
            "",
            &self.fqn,
            task.is_static,
            0,
            Some(Vec::new()),
            &mut seen,
            &self.used,
        );
        let mut writer = GraphTextWriter::new();
        for _ in 0..task.indent {
            writer.indent();
        }
        write_method_body_items_full_with_names(
            &mut writer,
            abc_rc,
            &body,
            &items,
            self.swf_version,
            self.script_index,
            self.class_index,
            vec![body_rc],
            &self.fqn,
            &seen,
            &self.used,
            cd.heuristic_local_names,
            cd.deobfuscation_mode,
            names,
        );
        Some((task.key, writer.as_str().to_string()))
    }
}

struct RenderCtx {
    indexing: Rc<AbcIndexing>,
    abc_rc: Option<Rc<Abc>>,
}

/// Pre-renders method/function trait bodies of one class on the
/// current Rayon pool when the pre-pass runs inside a parallel
/// batch. Returns without doing anything for sequential renders.
#[allow(
    clippy::too_many_arguments,
    reason = "class conversion arity mirrors the upstream signature"
)]
pub(crate) fn prefetch_method_bodies(
    abc: &Rc<Abc>,
    convert_data: &mut ConvertData,
    script_index: i32,
    class_index: i32,
    swf_version: i32,
    fully_qualified_names: &[DottedChain],
    traits: &[(Trait, bool)],
    body_indent: usize,
) {
    if !convert_data.prepass || convert_data.restored_statement_filter.is_some() {
        return;
    }
    let Some(seed) = convert_data.parallel_seed.clone() else {
        return;
    };
    if traits.len() < 2 {
        return;
    }
    let params = Params {
        seed: Arc::clone(&seed),
        abc_pos: convert_data.abc_pos,
        flags: WorkerFlags::from_convert_data(convert_data),
        swf_version,
        script_index,
        class_index,
        fqn: fully_qualified_names.to_vec(),
        used: HashSet::new(),
    };
    let tasks: Vec<RenderTask> = traits
        .iter()
        .filter_map(|(trait_, is_static)| {
            let method = trait_.method_info();
            let body_index = abc.bodies.iter().position(|b| b.method == method)?;
            Some(RenderTask {
                key: MethodCacheKey {
                    method,
                    class_index,
                    script_index,
                    is_static: *is_static,
                    initializer: 0,
                },
                body_index,
                is_static: *is_static,
                indent: body_indent,
            })
        })
        .collect();
    if tasks.is_empty() {
        return;
    }
    let results: Vec<(MethodCacheKey, String)> = tasks
        .par_iter()
        .map_init(
            || {
                let indexing = cached_indexing(params.seed.batch_id, params.seed.abcs.as_slice());
                let abc_rc = indexing.abcs().get(params.abc_pos).cloned();
                RenderCtx { indexing, abc_rc }
            },
            |ctx, task| params.run(task, ctx),
        )
        .flatten()
        .collect();
    for (key, text) in results {
        convert_data
            .rendered_methods
            .insert(key, Rc::from(text.as_str()));
    }
}
