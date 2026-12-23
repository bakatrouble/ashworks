// SPDX-License-Identifier: LGPL-3.0-or-later
//! AVM1 collection and validation for
//! `ffdec check`: action blocks are gathered
//! through the `ffdec-lib` tag reader
//! (`DoAction`, `DoInitAction`, button actions,
//! placement clip actions, recursing into
//! `DefineSprite` timelines) and every body is
//! decompiled through the AS2 conversion seam
//! exporters use
//! (`converter::script::actions_to_script`:
//! action reader, graph translate, AS2 IR
//! conversion, printing). A body that returns
//! no script or panics is one `Avm1Failure`;
//! panics are caught per body, like the
//! parallel AVM2 batch isolates its bodies.

use std::panic::{AssertUnwindSafe, catch_unwind};

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
use ffdec_lib::flash::types::clip_actions::ClipActions;
use ffdec_lib::flash::xfl::converter::script::actions_to_script;
use serde::Serialize;

use crate::panic_message;

/// One failed AVM1 body.
#[derive(Debug, Clone, Serialize)]
pub struct Avm1Failure {
    /// AVM1 block index within the file:
    /// ordinal among collected AVM1 blocks
    /// (blocks carrying at least one body) in
    /// encounter order.
    pub block: usize,
    /// Body index within its block.
    pub body: usize,
    /// Owning tag name (`DoAction`,
    /// `DoInitAction`, `DefineButton`,
    /// `DefineButton2`, `PlaceObject2` or
    /// `PlaceObject3`).
    pub tag: String,
    /// Failure message.
    pub error: String,
}

/// One collected AVM1 action body.
pub(crate) struct Avm1ActionStream {
    /// Raw action bytes.
    pub bytes: Vec<u8>,
    /// `DoInitAction` bodies convert with the
    /// inside-init-clip parameter set.
    pub inside_do_init_action: bool,
}

/// One collected AVM1 block: the bodies of a
/// single action-carrying tag.
pub(crate) struct Avm1Block {
    /// Ordinal among collected AVM1 blocks.
    pub index: usize,
    /// Tag name.
    pub tag: &'static str,
    /// Action bodies (never empty).
    pub bodies: Vec<Avm1ActionStream>,
}

/// Code kind of a parsed file from block
/// presence: AVM2 counts any `DoABC`/
/// `DoABC2` tag (mirroring the corpus
/// classifier, empty decoy blocks included);
/// AVM1 counts blocks carrying a body (a
/// stream starting with the `0x00` End
/// opcode, or empty, carries no body).
#[must_use]
pub(crate) fn code_kind(has_avm2: bool, has_avm1: bool) -> &'static str {
    match (has_avm1, has_avm2) {
        (true, true) => "both",
        (true, false) => "avm1-only",
        (false, true) => "avm2-only",
        (false, false) => "no-code",
    }
}

/// Whether the file carries any AVM2 tag
/// (top-level `DoAbc`/`DoAbc2`, including
/// decode-failed `Error` stubs and empty
/// payloads).
#[must_use]
pub(crate) fn has_avm2_tag(swf: &Swf) -> bool {
    swf.tags.iter().any(|tag| match tag {
        ResolvedTag::DoAbc(_) | ResolvedTag::DoAbc2(_) => true,
        ResolvedTag::Error(stub) => stub.tag.id == 72 || stub.tag.id == 82,
        _ => false,
    })
}

/// Action bodies of every AVM1 block in the
/// file, in encounter order, recursing into
/// `DefineSprite` sub-tags. Blocks whose
/// bodies are all empty (or absent) are not
/// collected. `Error` stubs for `DoAction`/
/// `DoInitAction` contribute their raw
/// payload (the sprite-id prefix stripped
/// for `DoInitAction`), mirroring the ABC
/// collector's `Error` handling; stubbed
/// button/placement tags carry no parsed
/// action records and are skipped.
#[must_use]
pub(crate) fn collect_avm1_blocks(swf: &Swf) -> Vec<Avm1Block> {
    let mut blocks = Vec::new();
    // Explicit stack (deep sprite nesting in
    // crafted files must not grow the call
    // stack); reversed pushes keep strict
    // file encounter order.
    let mut stack: Vec<&ResolvedTag> = swf.tags.iter().rev().collect();
    while let Some(tag) = stack.pop() {
        match tag {
            ResolvedTag::DefineSprite(sprite) => {
                stack.extend(sprite.sub_tags.iter().rev());
            }
            ResolvedTag::DoAction(tag) => push_block(
                &mut blocks,
                "DoAction",
                wrap_action_stream(tag.action_bytes.get_range_data(), false),
            ),
            ResolvedTag::DoInitAction(tag) => push_block(
                &mut blocks,
                "DoInitAction",
                wrap_action_stream(tag.action_bytes.get_range_data(), true),
            ),
            ResolvedTag::DefineButton(tag) => push_block(
                &mut blocks,
                "DefineButton",
                wrap_action_stream(tag.action_bytes.get_range_data(), false),
            ),
            ResolvedTag::DefineButton2(tag) => push_block(
                &mut blocks,
                "DefineButton2",
                tag.actions
                    .iter()
                    .flat_map(|action| {
                        wrap_action_stream(action.action_bytes.get_range_data(), false)
                    })
                    .collect(),
            ),
            ResolvedTag::PlaceObject2(tag) => push_block(
                &mut blocks,
                "PlaceObject2",
                clip_bodies(tag.clip_actions.as_ref(), swf.version),
            ),
            ResolvedTag::PlaceObject3(tag) => push_block(
                &mut blocks,
                "PlaceObject3",
                clip_bodies(tag.clip_actions.as_ref(), swf.version),
            ),
            ResolvedTag::Error(stub) if stub.tag.id == 12 => {
                let payload = stub
                    .payload_range()
                    .map_or_else(Vec::new, |range| range.get_range_data());
                push_block(&mut blocks, "DoAction", wrap_action_stream(payload, false));
            }
            ResolvedTag::Error(stub) if stub.tag.id == 59 => {
                let payload = stub
                    .payload_range()
                    .map_or_else(Vec::new, |range| range.get_range_data());
                let bytes = payload.get(2..).unwrap_or_default().to_vec();
                push_block(&mut blocks, "DoInitAction", wrap_action_stream(bytes, true));
            }
            _ => {}
        }
    }
    blocks
}

/// Decompiles every collected AVM1 body.
/// Returns the attempted body count and the
/// per-body failures (conversion returning
/// no script, or a caught panic).
#[must_use]
pub(crate) fn decompile_avm1_blocks(
    blocks: &[Avm1Block],
    version: i32,
) -> (usize, Vec<Avm1Failure>) {
    let mut attempted = 0_usize;
    let mut failures = Vec::new();
    for block in blocks {
        for (body_index, body) in block.bodies.iter().enumerate() {
            attempted += 1;
            let bytes = &body.bytes;
            let inside = body.inside_do_init_action;
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                actions_to_script(bytes, version, inside, false, "-", 0)
            }));
            let error = match outcome {
                Ok(Some(_)) => None,
                Ok(None) => Some(format!(
                    "AVM1 body {body_index} of {} failed to decompile",
                    block.tag
                )),
                Err(payload) => Some(format!("panic: {}", panic_message(&payload))),
            };
            if let Some(error) = error {
                failures.push(Avm1Failure {
                    block: block.index,
                    body: body_index,
                    tag: block.tag.to_string(),
                    error,
                });
            }
        }
    }
    (attempted, failures)
}

fn wrap_action_stream(bytes: Vec<u8>, inside_do_init_action: bool) -> Vec<Avm1ActionStream> {
    // 0x00 is the End opcode: an empty stream
    // or one starting with it carries no
    // actions (empty decoy blocks).
    match bytes.first() {
        None | Some(0) => Vec::new(),
        Some(_) => vec![Avm1ActionStream {
            bytes,
            inside_do_init_action,
        }],
    }
}

fn clip_bodies(clip_actions: Option<&ClipActions>, version: i32) -> Vec<Avm1ActionStream> {
    let Some(clip_actions) = clip_actions else {
        return Vec::new();
    };
    clip_actions
        .records(version)
        .into_iter()
        .flat_map(|record| wrap_action_stream(record.action_bytes.get_range_data(), false))
        .collect()
}

fn push_block(blocks: &mut Vec<Avm1Block>, tag: &'static str, bodies: Vec<Avm1ActionStream>) {
    if bodies.is_empty() {
        return;
    }
    let index = blocks.len();
    blocks.push(Avm1Block { index, tag, bodies });
}
