//! Framework closure traversal: DFS over prerequisites plus queue over dependencies.
//!
//! Split from `framework.rs`; see [`crate::framework`] for the Java map.

use std::collections::{HashMap, HashSet};

use flex_swc::{SwcCache, SwcContext};

use super::types::{
    DfsStack, DrainAction, Frame, FrameworkClosure, FrameworkError, FrameworkScript, ScriptEdges,
    Step, WorkQueue,
};

/// Script key: owning SWC + script name (same catalog name can win different defs).
fn script_key(hit: &flex_swc::DefHit) -> (String, String) {
    (hit.swc_location.clone(), hit.script_name.clone())
}

/// Resolve one def name to its next step: linked script key, extern,
/// local, or missing.
fn resolve_step<S: std::hash::BuildHasher>(
    name: &str,
    local_defs: &HashSet<String, S>,
    ctx: &SwcContext,
    forced_externs: &HashSet<String, S>,
) -> Step {
    let dotted = name.replace(':', ".");
    if forced_externs.contains(&crate::fold_qname(name)) {
        return Step::Extern(name.to_string());
    }
    if local_defs.contains(name)
        || local_defs.contains(&dotted)
        || local_defs.iter().any(|d| d.replace(':', ".") == dotted)
    {
        return Step::Local;
    }
    match ctx.lookup_def(name) {
        None => Step::Missing(name.to_string()),
        Some(hit) if hit.linkage.is_extern() => Step::Extern(name.to_string()),
        Some(hit) => Step::Script(script_key(hit)),
    }
}
/// Fetch a script's edges + ABC by one of its defs.
fn load_script(
    def: &str,
    ctx: &SwcContext,
    cache: &SwcCache,
) -> Result<(flex_swc::DefHit, ScriptEdges, Vec<u8>), FrameworkError> {
    let hit = ctx
        .lookup_def(def)
        .ok_or_else(|| FrameworkError::Index(format!("lost winner for {def}")))?;
    let edges = script_edges(ctx, def)
        .ok_or_else(|| FrameworkError::Index(format!("lost winner for {def}")))?;
    let abc = ctx.abc_for_def(cache, def).map_err(|e| match e {
        flex_swc::ContextError::NoAbcForScript { def, script } => {
            FrameworkError::NoAbc { def, script }
        }
        other => FrameworkError::Index(other.to_string()),
    })?;
    Ok((hit.clone(), edges, abc))
}
/// Prerequisite defs minus self-edges (a script naming its own defs is
/// trivially satisfied; Java's model never emits them since they would
/// read as circular).
fn prereqs_minus_self(prereqs: Vec<String>, own: &HashSet<String>) -> Vec<String> {
    prereqs
        .into_iter()
        .filter(|d| {
            let dd = d.replace(':', ".");
            !own.iter().any(|o| o.replace(':', ".") == dd)
        })
        .collect()
}
/// Record an extern reference once.
fn record_extern(seen: &mut HashSet<String>, extern_refs: &mut Vec<String>, name: String) {
    if seen.insert(name.clone()) {
        extern_refs.push(name);
    }
}
/// Record an unresolved reference once.
fn record_missing(seen: &mut HashSet<String>, unresolved: &mut Vec<String>, name: String) {
    if seen.insert(name.clone()) {
        unresolved.push(name);
    }
}

/// Classify one deferred dependency without touching traversal state.
fn drain_one<S: std::hash::BuildHasher>(
    dep: &str,
    visited: &HashMap<(String, String), usize>,
    local_defs: &HashSet<String, S>,
    ctx: &SwcContext,
    forced_externs: &HashSet<String, S>,
) -> DrainAction {
    match resolve_step(dep, local_defs, ctx, forced_externs) {
        Step::Local => DrainAction::Skip,
        Step::Extern(name) => DrainAction::Extern(name),
        Step::Missing(name) => DrainAction::Missing(name),
        Step::Script(key) => {
            if visited.contains_key(&key) {
                DrainAction::Skip
            } else {
                DrainAction::Push(dep.to_string())
            }
        }
    }
}
/// Seed one DFS pass over a start script's prerequisites.
fn seed_dfs(
    start_name: &str,
    key: (String, String),
    ctx: &SwcContext,
    cache: &SwcCache,
) -> Result<(DfsStack, HashSet<(String, String)>), FrameworkError> {
    let mut stack: DfsStack = Vec::new();
    let (hit, edges, _) = load_script(start_name, ctx, cache)?;
    let own: HashSet<String> = hit.defs.iter().cloned().collect();
    stack.push((
        Frame {
            key: key.clone(),
            def: start_name.to_string(),
        },
        prereqs_minus_self(edges.prereqs, &own),
        0,
    ));
    Ok((stack, HashSet::from([key])))
}
/// Classify one traversal start: the linked script key, or `None` when
/// the start needs no DFS (local, extern, missing, or already visited).
#[allow(
    clippy::too_many_arguments,
    reason = "traversal state threaded through classify_start; grouping churns every call site"
)]
fn classify_start<S: std::hash::BuildHasher>(
    start_name: &str,
    visited: &HashMap<(String, String), usize>,
    local_defs: &HashSet<String, S>,
    ctx: &SwcContext,
    forced_externs: &HashSet<String, S>,
    seen_extern: &mut HashSet<String>,
    seen_unresolved: &mut HashSet<String>,
    closure: &mut FrameworkClosure,
) -> Option<(String, String)> {
    match resolve_step(start_name, local_defs, ctx, forced_externs) {
        Step::Local => None,
        Step::Extern(name) => {
            record_extern(seen_extern, &mut closure.extern_refs, name);
            None
        }
        Step::Missing(name) => {
            record_missing(seen_unresolved, &mut closure.unresolved, name);
            None
        }
        Step::Script(key) => {
            if visited.contains_key(&key) {
                None
            } else {
                Some(key)
            }
        }
    }
}
/// Push one prerequisite script frame (cycle-checked).
fn push_child_frame(
    child_key: (String, String),
    child_def: String,
    visited: &HashMap<(String, String), usize>,
    on_stack: &mut HashSet<(String, String)>,
    stack: &mut DfsStack,
    ctx: &SwcContext,
    cache: &SwcCache,
) -> Result<(), FrameworkError> {
    if visited.contains_key(&child_key) {
        return Ok(());
    }
    if on_stack.contains(&child_key) {
        return Err(FrameworkError::Cycle(child_def));
    }
    let (hit, edges, _) = load_script(&child_def, ctx, cache)?;
    let own: HashSet<String> = hit.defs.iter().cloned().collect();
    on_stack.insert(child_key.clone());
    stack.push((
        Frame {
            key: child_key,
            def: child_def,
        },
        prereqs_minus_self(edges.prereqs, &own),
        0,
    ));
    Ok(())
}
/// Shared read-only inputs for [`record_visit`]: the SWC lookup context,
/// its script cache, and whether plain dependency edges traverse.
struct VisitInputs<'a> {
    ctx: &'a SwcContext,
    cache: &'a SwcCache,
    inheritance_only: bool,
    /// Configured locales: each `[ResourceBundle]` edge fans out per locale.
    locales: &'a [String],
}
/// Visit one script whose prerequisites are all visited (post-order).
fn record_visit(
    frame_key: (String, String),
    frame_def: &str,
    visited: &mut HashMap<(String, String), usize>,
    closure: &mut FrameworkClosure,
    deferred: &mut Vec<String>,
    inputs: &VisitInputs<'_>,
) -> Result<(), FrameworkError> {
    if visited.contains_key(&frame_key) {
        return Ok(());
    }
    let (hit, edges, abc) = load_script(frame_def, inputs.ctx, inputs.cache)?;
    // Plain dependencies join the queue (Java's `di` drain) — skipped
    // entirely under `-include-inheritance-dependencies-only` (Java's
    // `LinkState` never populates `di` then).
    let mut deps = edges.prereqs.clone();
    if !inputs.inheritance_only {
        deferred.extend(edges.deps.iter().cloned());
        for dep in &edges.deps {
            if !deps.contains(dep) {
                deps.push(dep.clone());
            }
        }
        // `[ResourceBundle]` edges come from the script's own ABC
        // (`checkResourceBundles`), one `$locale` def per configured locale.
        for bundle in crate::resource_bundles::resource_bundle_names(&abc) {
            for locale in inputs.locales {
                let id = crate::resource_bundles::resource_bundle_id(locale, &bundle);
                deferred.push(id.clone());
                if !deps.contains(&id) {
                    deps.push(id);
                }
            }
        }
    }
    let library_metadata = super::types::library_keep_names(inputs.cache, &hit);
    let idx = closure.scripts.len();
    closure.scripts.push(FrameworkScript {
        script_name: hit.script_name.clone(),
        swc_location: hit.swc_location.clone(),
        linkage: hit.linkage,
        defs: hit.defs.clone(),
        deps,
        abc,
        library_metadata,
    });
    visited.insert(frame_key, idx);
    Ok(())
}

fn script_edges(ctx: &SwcContext, def: &str) -> Option<ScriptEdges> {
    let hit = ctx.lookup_def(def)?;
    let mut prereqs = Vec::new();
    let mut deps = Vec::new();
    for (id, ty) in &hit.deps {
        if ty.as_deref() == Some("i") {
            if !prereqs.contains(id) {
                prereqs.push(id.clone());
            }
        } else if !deps.contains(id) {
            deps.push(id.clone());
        }
    }
    Some(ScriptEdges { prereqs, deps })
}

/// Resolve the dependency closure of `roots` against the SWC context.
///
/// Mirrors `DependencyWalker.traverse(frameClasses, state, allowExternal =
/// true, exportIncludes = true, includeInheritanceDependenciesOnly =
/// `inheritance_only`)`: `roots` are the compiled units' references,
/// `local_defs` the compiled units' own definitions (framework→unit edges
/// are satisfied, like the shared `LinkState` in Java), extern-linkage defs
/// land in [`FrameworkClosure::extern_refs`], `Include` defs force-link even
/// when unreferenced. `forced_externs` classify as externs before the
/// catalog lookup (CSS `CssCompiler.preprocess` set). Only actually-
/// reachable scripts are returned, ordered prerequisites-first (the
/// `SimpleMovie`/`FlexMovie` export order). With `inheritance_only` plain
/// `s`/`e`/`n` edges never join the queue — only `i` prerequisites traverse.
pub fn resolve_framework_closure<S: std::hash::BuildHasher>(
    roots: &[String],
    local_defs: &HashSet<String, S>,
    ctx: &SwcContext,
    cache: &SwcCache,
    inheritance_only: bool,
    locales: &[String],
    forced_externs: &HashSet<String, S>,
) -> Result<FrameworkClosure, FrameworkError> {
    let mut closure = FrameworkClosure::default();
    // (swc, script) → index into `closure.scripts` (visited).
    let mut visited: HashMap<(String, String), usize> = HashMap::new();
    // Defs already recorded as extern/unresolved (dedup).
    let mut seen_extern: HashSet<String> = HashSet::new();
    let mut seen_unresolved: HashSet<String> = HashSet::new();

    // Roots: caller references + force-linked includes (Java's
    // `exportIncludes` adds them to the traversal set).
    let mut work = WorkQueue::default();
    for root in roots {
        work.push(root.clone());
    }
    let mut includes: Vec<String> = ctx.includes().iter().cloned().collect();
    includes.sort();
    for inc in includes {
        work.push(inc);
    }

    while let Some(start_name) = work.pop_front() {
        // Classify the start def first (extern/local/missing/script).
        let Some(key) = classify_start(
            &start_name,
            &visited,
            local_defs,
            ctx,
            forced_externs,
            &mut seen_extern,
            &mut seen_unresolved,
            &mut closure,
        ) else {
            continue;
        };

        // Iterative DFS over prerequisites (mirrors the `stack` half of
        // `DependencyWalker.traverse`); plain dependencies join `queue`
        // after their script is visited (the `queue`/`di` half).
        let (mut stack, mut on_stack) = seed_dfs(&start_name, key, ctx, cache)?;

        // Deferred plain deps collected at visit time.
        let mut deferred: Vec<String> = Vec::new();

        while let Some((frame, children, cursor)) = stack.last_mut() {
            if *cursor < children.len() {
                let child_def = children[*cursor].clone();
                *cursor += 1;
                match resolve_step(&child_def, local_defs, ctx, forced_externs) {
                    Step::Local => continue,
                    Step::Extern(name) => {
                        record_extern(&mut seen_extern, &mut closure.extern_refs, name);
                        continue;
                    }
                    Step::Missing(name) => {
                        record_missing(&mut seen_unresolved, &mut closure.unresolved, name);
                        continue;
                    }
                    Step::Script(child_key) => {
                        push_child_frame(
                            child_key,
                            child_def,
                            &visited,
                            &mut on_stack,
                            &mut stack,
                            ctx,
                            cache,
                        )?;
                    }
                }
                continue;
            }
            // All prereqs visited — visit this script (post-order: prereqs
            // land earlier in `closure.scripts`, like `exportUnitOnFrame`
            // order after `topologicalSort`).
            let frame_key = frame.key.clone();
            let frame_def = frame.def.clone();
            let done = on_stack.remove(&frame_key);
            debug_assert!(done);
            stack.pop();
            let visit = VisitInputs {
                ctx,
                cache,
                inheritance_only,
                locales,
            };
            record_visit(
                frame_key,
                &frame_def,
                &mut visited,
                &mut closure,
                &mut deferred,
                &visit,
            )?;
        }
        for dep in deferred.drain(..) {
            match drain_one(&dep, &visited, local_defs, ctx, forced_externs) {
                DrainAction::Push(name) => work.push(name),
                DrainAction::Extern(name) => {
                    record_extern(&mut seen_extern, &mut closure.extern_refs, name);
                }
                DrainAction::Missing(name) => {
                    record_missing(&mut seen_unresolved, &mut closure.unresolved, name);
                }
                DrainAction::Skip => {}
            }
        }
    }

    closure.extern_refs.sort();
    closure.unresolved.sort();
    Ok(closure)
}
