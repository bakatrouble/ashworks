//! One-shot emit + encode entry points.

use super::{ClassChainSource, EmitStats, Emitter, Result};
use ash_asc_parser::ast as A;
use std::collections::HashSet;

/// One-shot: emit + encode.
pub fn emit_program(prog: &A::Program) -> Result<(Vec<u8>, EmitStats)> {
    emit_program_with(prog, None)
}

/// One-shot with an external base-chain source (see [`ClassChainSource`]).
pub fn emit_program_with(
    prog: &A::Program,
    chains: Option<&dyn ClassChainSource>,
) -> Result<(Vec<u8>, EmitStats)> {
    let mut em = Emitter::new();
    let mut stats = em.emit_program_with(prog, chains)?;
    let bytes = em.finish();
    stats.bytes = bytes.len();
    Ok((bytes, stats))
}

/// One-shot with external chains and the forward-reference placeholder set
/// ([`Emitter::set_placeholders`]): classes defined in this unit that an
/// earlier unit type-references get script slot `0` and the runtime
/// self-lookup dance, mirroring the reference's joint compilation.
pub fn emit_program_with_placeholders<S: std::hash::BuildHasher>(
    prog: &A::Program,
    chains: Option<&dyn ClassChainSource>,
    placeholders: HashSet<String, S>,
) -> Result<(Vec<u8>, EmitStats)> {
    let mut em = Emitter::new();
    em.set_placeholders(placeholders);
    let mut stats = em.emit_program_with(prog, chains)?;
    let bytes = em.finish();
    stats.bytes = bytes.len();
    Ok((bytes, stats))
}
