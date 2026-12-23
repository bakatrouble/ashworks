// SPDX-License-Identifier: LGPL-3.0-or-later
//! Parallel batch method-body decompile seam
//! (performance adaptation,
//! NOT a Java port — Java FFDec decompiles bodies
//! sequentially here).
//!
//! Deviation (documented, user direction 2026-12-17): Java has no
//! batch body API; per-body work mirrors the sample probe (decode +
//! debug names + fresh `ConvertData`/`ScopeStack`, then
//! `toGraphTargetItems` and IR-token rendering with a shared
//! `LocalData`). Only the *scheduling* differs: bodies run on a rayon
//! pool, results collected in index order, panics become failure
//! entries (same mapping as the probe) — seq/par identical.
//!
//! The decode now runs Java's unconditional convert prelude
//! (`convert_prelude`: `markVirtualAddresses`,
//! `markInvalidMultinameOperands`, `removeInvalidExceptionHandlers`,
//! `fixJumps` — `MethodBody.java:666-676`, `AVM2Code.java:3438`)
//! instead of the probe's raw decode: corpus bodies carrying
//! invalid jump targets (obfuscator junk) otherwise queued
//! window `-1` in `makeGraph` and failed whole, where Java
//! ignores/removes the offending instructions in `fixJumps`
//! before graph building. Still skipped vs Java's
//! mode-0 convert: the `PushFalseIfFalse` pass and the
//! invalid-handler warning comments (probe-identical text).
//!
//! Why rendered text leaves the worker: graph items are built
//! on `Rc<RefCell<...>>` and are not `Send` — parallelism is
//! ACROSS bodies, never inside one graph. Each worker builds
//! its own `Rc<Abc>` per chunk and returns only `Send` data:
//! item count + rendered text, or the failure message.
use crate::flash::abc::avm2::avm2_code::Avm2CodeToGraphExt;
use crate::flash::abc::avm2::avm2_code::to_graph_target_items_inputs::{
    ToGraphTargetItemsInputs, ToGraphTargetItemsOutputs,
};
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::traits::trait_convert::hook_install::{
    install_convert_hooks, install_shared_hooks,
};
use crate::graph::fast_hasher::fast_hash_map;
use crate::graph::model::local_data::LocalDataParts;
use crate::graph::scope_stack::ScopeStack;
use crate::ir::lower::body_source;
use crate::ir::names::PrintCtx;
use ash_abc_core::structured::{Abc, MethodBody};
use rayon::prelude::*;
use std::cell::RefCell;
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
/// Path label handed to `toGraphTargetItems`
/// (the probe uses `"sdt-probe"`; Java uses a
/// debug path only). Constant so sequential and
/// parallel runs agree byte for byte.
const BATCH_PATH: &str = "batch-decompile";
/// Stack reservation for decompile workers.
///
/// `printGraph` recursion is deep but finite:
/// its level is bounded by the part count
/// (Java `Graph.java:4748` throws past
/// `allParts.size() + 1`; the port throws at
/// the same bound). A long chain of nested
/// if-branches therefore recurses thousands of
/// levels (plus nested-item clone/render/drop
/// recursion over the resulting tree), which
/// exceeds the default 2 MiB rayon worker /
/// 8 MiB main-thread stacks and aborted the
/// process with a native stack overflow on
/// large corpus bodies. Reserving 256 MiB of
/// virtual stack per worker (pages are
/// committed on use) keeps every bounded
/// depth runnable on both paths below.
pub(crate) const DECOMPILE_WORKER_STACK_SIZE: usize = 256 * 1024 * 1024;

/// Builds a decompile pool of exactly `threads`
/// workers (`0` = rayon default sizing) with
/// [`DECOMPILE_WORKER_STACK_SIZE`]. Build failure
/// panics immediately — no retry, no fallback,
/// no inline execution (user direction
/// 2026-12-18: seq/par environment-identical by
/// construction, pool-of-1 minimum).
pub(crate) fn build_decompile_pool(threads: usize) -> rayon::ThreadPool {
    match rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .stack_size(DECOMPILE_WORKER_STACK_SIZE)
        .build()
    {
        Ok(pool) => pool,
        Err(err) => panic!("decompile pool build failed ({err})"),
    }
}

/// One body failure (typed batch seam).
///
/// `Panicked` is the last-resort net for true invariants
/// and Java-port exception sites; its message comes from
/// the shared [`panic_message`]
/// mapping. Display strings match the pre-240 string
/// failures byte for byte.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BatchBodyError {
    /// Requested body index is not in `Abc.bodies`.
    #[error("body index {index} out of range")]
    BodyIndexOutOfRange {
        /// Requested index into `Abc.bodies`.
        index: usize,
    },
    /// The body panicked; payload mapped via
    /// [`panic_message`].
    #[error("body {body_index} (method {method}): {message}")]
    Panicked {
        /// Index into `Abc.bodies`.
        body_index: usize,
        /// Owning method index.
        method: u32,
        /// Mapped panic message.
        message: String,
    },
}

/// Bytes-entry failure (ABC decode before any body runs).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BatchDecompileError {
    /// `decode_abc` failure message.
    #[error("decode_abc failed: {message}")]
    DecodeAbc {
        /// Decoder error text.
        message: String,
    },
}

/// One body outcome (success or typed failure).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchBodyOutcome {
    /// Index into `Abc.bodies` (position in the
    /// requested index list is the vec position).
    pub body_index: usize,
    /// Owning method index (0 when the requested
    /// index is out of range).
    pub method: u32,
    /// Graph items produced (0 on failure).
    pub item_count: usize,
    /// Rendered text: per-item appends concatenated
    /// (empty on failure).
    pub text: String,
    /// Typed failure (`None` on success).
    pub failure: Option<BatchBodyError>,
}

impl BatchBodyOutcome {
    /// Whether the body decompiled cleanly.
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.failure.is_none()
    }
}

// Last panic message captured by the installed hook on
// this thread (consumed by `panic_message`).
thread_local! {
    static LAST_PANIC_MESSAGE: RefCell<Option<String>> =
        const { RefCell::new(None) };
}

static PANIC_HOOK: std::sync::Once = std::sync::Once::new();

/// Installs (once, process-wide) a panic hook that records
/// `payload_as_str()` into thread-local storage before
/// chaining to the previous hook.
///
/// Why: on current toolchains (rustc 1.100 verified) the
/// `catch_unwind` payload is an opaque wrapper — neither
/// `&str` nor `String` downcasts succeed, even for literal
/// panics — so the message text exists only via
/// `PanicHookInfo::payload_as_str()` inside a hook. Batch
/// entry points install this lazily; the previous hook
/// still runs, preserving default stderr reporting.
pub fn install_panic_message_hook() {
    PANIC_HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let captured = info.payload_as_str().map(str::to_owned);
            LAST_PANIC_MESSAGE.with(|slot| *slot.borrow_mut() = captured);
            previous(info);
        }));
    });
}

/// Panic payload to a one-line message.
///
/// Shared mapping for every batch seam and the CLI (``):
/// string payloads verbatim, boxed errors by display, anything
/// else named by payload type — never a bare "unknown panic",
/// which masked every failure in the corpus cluster that
/// motivated this helper.
#[must_use]
pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else if let Some(e) = payload.downcast_ref::<Box<dyn std::error::Error + Send + Sync>>() {
        e.to_string()
    } else if let Some(e) = payload.downcast_ref::<std::io::Error>() {
        e.to_string()
    } else if let Some(captured) = LAST_PANIC_MESSAGE.with(|slot| slot.borrow_mut().take()) {
        captured
    } else {
        // No stable concrete-type name exists for a trait-object
        // payload; the dynamic TypeId at least distinguishes
        // payload types across failures for clustering.
        format!(
            "unknown panic (payload type: {:?})",
            std::any::Any::type_id(payload)
        )
    }
}

/// Decompiles one body on the current thread
/// (probe-identical construction; see module doc).
fn decompile_one(abc: &Rc<Abc>, body_index: usize) -> BatchBodyOutcome {
    let Some(body) = abc.bodies.get(body_index) else {
        return BatchBodyOutcome {
            body_index,
            method: 0,
            item_count: 0,
            text: String::new(),
            failure: Some(BatchBodyError::BodyIndexOutOfRange { index: body_index }),
        };
    };
    let method = body.method;
    let result = catch_unwind(AssertUnwindSafe(|| decompile_render_one_method(abc, body)));
    match result {
        Ok((item_count, text)) => BatchBodyOutcome {
            body_index,
            method,
            item_count,
            text,
            failure: None,
        },
        Err(payload) => BatchBodyOutcome {
            body_index,
            method,
            item_count: 0,
            text: String::new(),
            failure: Some(BatchBodyError::Panicked {
                body_index,
                method,
                message: panic_message(&payload),
            }),
        },
    }
}

/// The probe body proper: decode, translate,
/// render the body (IR tokens after conversion and
/// the final passes, shared `LocalData`).
fn decompile_render_one_method(abc: &Rc<Abc>, body: &MethodBody) -> (usize, String) {
    // Java convert prelude (MethodBody.java:666-676) on a
    // cloned body: fixJumps drops instructions with invalid
    // jump targets before graph building.
    let (converted_body, mut code, _warnings) = super::convert_prelude(abc, body, BATCH_PATH);
    let local_reg_names = code
        .get_local_reg_names_from_debug(abc, i32::try_from(converted_body.max_locals).unwrap_or(0));
    let mut convert_data = ConvertData::new();
    install_convert_hooks(&mut convert_data);
    let mut seen_methods: HashSet<i32> = HashSet::new();
    let body_ir = code.to_graph_target_items(
        &ToGraphTargetItemsInputs {
            used_deobfuscations: HashSet::new(),
            swf_version: 10,
            call_stack: Vec::new(),
            abc_index: None,
            this_has_default_to_primitive: true,
            path: BATCH_PATH,
            method_index: i32::try_from(body.method).unwrap_or(0),
            is_static: false,
            script_index: 0,
            class_index: -1,
            abc: abc.clone(),
            body: Some(Rc::new(converted_body)),
            local_reg_names,
            scope_stack: Rc::new(RefCell::new(ScopeStack::new(true))),
            initializer_type: 0,
            fully_qualified_names: Vec::new(),
            init_traits: None,
            static_operation: 0,
            local_reg_assignment_ips: Rc::new(RefCell::new(fast_hash_map())),
            init_trait_classes: Vec::new(),
        },
        &mut ToGraphTargetItemsOutputs {
            convert_data: &mut convert_data,
            seen_methods: &mut seen_methods,
        },
    );
    let count = body_ir.stmts.len();
    let mut local_data = LocalDataParts::new();
    install_shared_hooks(&mut local_data.shared);
    let print_ctx = PrintCtx::from_local_data(
        &local_data.shared,
        &local_data.state,
        crate::ir::Dialect::As3,
    );
    let text = body_source(&print_ctx, &body_ir);
    (count, text)
}

/// Sequential reference: bodies in list order on
/// a pool-of-1 worker (never inline on the
/// caller thread) so seq/par are
/// environment-identical by construction — same
/// [`DECOMPILE_WORKER_STACK_SIZE`] stack and
/// fresh thread-local lifecycle as the parallel
/// pool (user direction 2026-12-18).
#[must_use]
pub fn decompile_bodies_sequential(abc: &Abc, body_indices: &[usize]) -> Vec<BatchBodyOutcome> {
    install_panic_message_hook();
    let pool = build_decompile_pool(1);
    pool.install(|| {
        let abc_rc = Rc::new(abc.clone());
        body_indices
            .iter()
            .map(|&index| decompile_one(&abc_rc, index))
            .collect::<Vec<BatchBodyOutcome>>()
    })
}

/// Parallel batch: independent bodies on a rayon
/// pool of `threads` workers (0 = pool default
/// sizing; 1 = pool of one worker), collected in
/// request order. Always pool-executed — no
/// sequential fallback for any size (user
/// direction 2026-12-18); outputs identical to
/// the sequential (pool-of-1) reference.
#[must_use]
pub fn decompile_bodies_parallel(
    abc: &Abc,
    body_indices: &[usize],
    threads: usize,
) -> Vec<BatchBodyOutcome> {
    install_panic_message_hook();
    let pool = build_decompile_pool(threads);
    // Chunk so each task pays one Abc clone (its
    // own Rc) and reuses it for several bodies;
    // rayon `par_chunks` collect is index-ordered.
    let chunk_words = pool.current_num_threads().saturating_mul(4).max(1);
    let chunk_size = body_indices.len().div_ceil(chunk_words).max(1);
    pool.install(|| {
        body_indices
            .par_chunks(chunk_size)
            .flat_map_iter(|chunk| {
                let abc_rc = Rc::new(abc.clone());
                chunk
                    .iter()
                    .map(move |&index| decompile_one(&abc_rc, index))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<BatchBodyOutcome>>()
    })
}

/// All body indices of an ABC, in order.
#[must_use]
pub fn all_body_indices(abc: &Abc) -> Vec<usize> {
    (0..abc.bodies.len()).collect()
}

/// Bytes entry (sequential): decode once on the
/// caller thread, decompile every body on the
/// pool-of-1 sequential reference.
pub fn decompile_abc_bodies_sequential(
    abc_bytes: &[u8],
) -> Result<Vec<BatchBodyOutcome>, BatchDecompileError> {
    install_panic_message_hook();
    let abc = ash_abc_core::structured::decode_abc(abc_bytes).map_err(|e| {
        BatchDecompileError::DecodeAbc {
            message: e.to_string(),
        }
    })?;
    Ok(decompile_bodies_sequential(&abc, &all_body_indices(&abc)))
}

/// Bytes entry (parallel): decode once on the
/// caller thread, decompile every body on the pool.
pub fn decompile_abc_bodies_parallel(
    abc_bytes: &[u8],
    threads: usize,
) -> Result<Vec<BatchBodyOutcome>, BatchDecompileError> {
    install_panic_message_hook();
    let abc = ash_abc_core::structured::decode_abc(abc_bytes).map_err(|e| {
        BatchDecompileError::DecodeAbc {
            message: e.to_string(),
        }
    })?;
    Ok(decompile_bodies_parallel(
        &abc,
        &all_body_indices(&abc),
        threads,
    ))
}
