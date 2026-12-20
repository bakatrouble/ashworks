//! Trait metadata attachment (mirrors `ActionBlockEmitter.addMetadata`
//! / `addMetadataInfo` and, behind [`Emitter::set_strip_embed_metadata`],
//! Flex `BytecodeEmitter.addMetadata`).
//!
//! Rules carried over from the reference:
//! - Slot metadata order is the parser's backward-scan order:
//!   user annotations in REVERSE source order (`NodeFactory.
//!   statementList` appends preceding metadata while scanning back
//!   from the definition), then synthesized entries appended by
//!   `MetaDataEvaluator` (constructor help, then position help).
//! - Entries dedup by the concatenated id+key+value text across the
//!   whole file; pool strings intern name, then per item key, value.
//! - `__go_to_definition_help` / `__go_to_ctor_definition_help`
//!   entries are synthesized only in debug mode (the reference
//!   `MetaDataEvaluator(debug, …)` position gate), with the
//!   definition's name offset as `pos`. Behind
//!   [`Emitter::set_go_to_file`] (`addGoToDefinitionHelpFile`) a
//!   leading `file=` item carries the error origin first
//!   (`MetaDataEvaluator.java:859-864`). AST-generated units
//!   ([`Emitter::set_go_to_pos_zero`]) record position 0 instead.

use super::MetaRec;
use ash_asc_parser::ast as A;

/// Script-trait metadata deferred to program finish. The reference
/// `ActionBlockEmitter.FinishProgram` (`ActionBlockEmitter.java:2837`)
/// emits every script trait — and mints its metadata strings — only
/// after the `$init` body (`CodeGenerator.java:4070` calls it after
/// `FinishMethod`), so script metadata interns after the `$init`
/// class-publish dances, not at each definition site.
pub(super) enum PendingScriptMetadataKind {
    /// `script_class_metadata` shape (class/interface script traits).
    Class { ctor_offset: Option<usize> },
    /// `member_metadata` shape (script var/function traits).
    Member,
}

pub(super) struct PendingScriptMetadata {
    pub(super) script_idx: usize,
    pub(super) trait_idx: usize,
    pub(super) user: Vec<A::MetaData>,
    pub(super) name_offset: Option<usize>,
    pub(super) kind: PendingScriptMetadataKind,
}

/// Synthesized IDE help entry (`pos` = name-token offset; a leading
/// `file=` item first when [`Emitter::set_go_to_file`] is on,
/// mirroring `makePositionMetadata`, `MetaDataEvaluator.java:859-869`).
fn go_to_meta(em: &super::Emitter<'_>, id: &str, pos: usize) -> A::MetaData {
    let mut items = Vec::with_capacity(2);
    if em.go_to_file {
        items.push(A::MetaItem {
            key: Some(ash_asc_parser::Symbol::intern("file")),
            // `cx.getErrorOrigin()`: the parser origin, `""` when
            // none was recorded (`Context.java:472-475`); the Rust
            // equivalent is the driver-supplied source name.
            value: em.source_name.clone().unwrap_or_default(),
        });
    }
    items.push(A::MetaItem {
        key: Some(ash_asc_parser::Symbol::intern("pos")),
        value: pos.to_string(),
    });
    A::MetaData {
        id: ash_asc_parser::Symbol::intern(id),
        items,
        span: ash_asc_parser::lexer::Span::default(),
    }
}

impl super::Emitter<'_> {
    /// Drop `Embed` entries at attach (Flex `BytecodeEmitter` with
    /// the default `keep-as3-metadata`, which keeps `Embed` only
    /// when named). The returned list stays `Some` when filtering
    /// empties it, mirroring the reference empty-but-non-null list:
    /// the trait keeps its metadata flag with a zero count.
    pub fn set_strip_embed_metadata(&mut self, on: bool) {
        self.strip_embed = on;
    }

    /// Attach one trait's metadata: user annotations reversed, then
    /// `synth` in order. `None` when the trait carries no metadata
    /// at all (flag clear).
    pub(super) fn trait_metadata(
        &mut self,
        user: &[A::MetaData],
        synth: &[A::MetaData],
    ) -> Option<Vec<u32>> {
        if user.is_empty() && synth.is_empty() {
            return None;
        }
        let mut out = Vec::new();
        for meta in user.iter().rev().chain(synth.iter()) {
            if self.strip_embed && meta.id == "Embed" {
                continue;
            }
            out.push(self.add_metadata_info(meta));
        }
        Some(out)
    }

    /// Member trait metadata: user annotations plus, in debug mode,
    /// the `__go_to_definition_help` position entry.
    pub(super) fn member_metadata(
        &mut self,
        user: &[A::MetaData],
        name_offset: Option<usize>,
    ) -> Option<Vec<u32>> {
        let synth: Vec<A::MetaData> = match (self.debug, name_offset) {
            (true, Some(pos)) => {
                vec![go_to_meta(
                    self,
                    "__go_to_definition_help",
                    self.go_to_pos(pos),
                )]
            }
            _ => Vec::new(),
        };
        self.trait_metadata(user, &synth)
    }

    /// Class/interface script-trait metadata: user annotations plus,
    /// in debug mode, the constructor help entry (explicit ctors
    /// only) and the class position entry, in that order.
    pub(super) fn script_class_metadata(
        &mut self,
        user: &[A::MetaData],
        name_offset: Option<usize>,
        ctor_offset: Option<usize>,
    ) -> Option<Vec<u32>> {
        let mut synth = Vec::new();
        if self.debug {
            if let Some(pos) = ctor_offset {
                synth.push(go_to_meta(
                    self,
                    "__go_to_ctor_definition_help",
                    self.go_to_pos(pos),
                ));
            }
            if let Some(pos) = name_offset {
                synth.push(go_to_meta(
                    self,
                    "__go_to_definition_help",
                    self.go_to_pos(pos),
                ));
            }
        }
        self.trait_metadata(user, &synth)
    }

    /// Queue one script trait's class-shaped metadata for the
    /// `FinishProgram` flush (see `PendingScriptMetadata`); the trait
    /// record rides along with `metadata: None` until then.
    pub(super) fn defer_script_class_metadata(
        &mut self,
        script_idx: usize,
        trait_idx: usize,
        user: &[A::MetaData],
        name_offset: Option<usize>,
        ctor_offset: Option<usize>,
    ) {
        self.pending_script_metadata.push(PendingScriptMetadata {
            script_idx,
            trait_idx,
            user: user.to_vec(),
            name_offset,
            kind: PendingScriptMetadataKind::Class { ctor_offset },
        });
    }

    /// Queue one script trait's member-shaped metadata for the
    /// `FinishProgram` flush (see `PendingScriptMetadata`).
    pub(super) fn defer_member_metadata(
        &mut self,
        script_idx: usize,
        trait_idx: usize,
        user: &[A::MetaData],
        name_offset: Option<usize>,
    ) {
        self.pending_script_metadata.push(PendingScriptMetadata {
            script_idx,
            trait_idx,
            user: user.to_vec(),
            name_offset,
            kind: PendingScriptMetadataKind::Member,
        });
    }

    /// Mint every queued script trait's metadata (the reference
    /// `FinishProgram` point: after the `$init` body and its
    /// `FinishMethod`, `CodeGenerator.java:4070`).
    pub(super) fn flush_pending_script_metadata(&mut self) {
        let pending = std::mem::take(&mut self.pending_script_metadata);
        if pending.is_empty() {
            return;
        }
        let mut resolved: Vec<(usize, usize, Option<Vec<u32>>)> = Vec::with_capacity(pending.len());
        for job in pending {
            let metadata = match job.kind {
                PendingScriptMetadataKind::Class { ctor_offset } => {
                    self.script_class_metadata(&job.user, job.name_offset, ctor_offset)
                }
                PendingScriptMetadataKind::Member => {
                    self.member_metadata(&job.user, job.name_offset)
                }
            };
            resolved.push((job.script_idx, job.trait_idx, metadata));
        }
        for (script_idx, trait_idx, metadata) in resolved {
            if let Some(trait_rec) = self
                .scripts
                .get_mut(script_idx)
                .and_then(|script| script.traits.get_mut(trait_idx))
            {
                trait_rec.metadata = metadata;
            }
        }
    }

    /// Intern one entry (or reuse the deduped one), mirroring
    /// `addMetadataInfo`: name string first, then per item the key
    /// string (0 when keyless) and the value string.
    fn add_metadata_info(&mut self, meta: &A::MetaData) -> u32 {
        let name_idx = self.pool.string(&meta.id);
        let mut keys = Vec::with_capacity(meta.items.len());
        let mut values = Vec::with_capacity(meta.items.len());
        let mut dedup_key = meta.id.to_string();
        for item in &meta.items {
            match &item.key {
                Some(key) => {
                    keys.push(self.pool.string(key));
                    dedup_key.push_str(key.as_str());
                }
                None => keys.push(0),
            }
            dedup_key.push_str(&item.value);
            values.push(self.pool.string(&item.value));
        }
        if let Some(&idx) = self.metadata_map.get(&dedup_key) {
            return idx;
        }
        let idx = self.metadata.len() as u32;
        self.metadata.push(MetaRec {
            name_idx,
            keys,
            values,
        });
        self.metadata_map.insert(dedup_key, idx);
        idx
    }

    /// Metadata-table entry count (stats/diagnostics).
    pub(super) fn metadata_count(&self) -> usize {
        self.metadata.len()
    }

    /// Synthesized go-to entries record definition position 0 (the
    /// reference AST-generated unit: `Node` positions default to 0,
    /// `Node.java:345-353`, and `MetaDataEvaluator` reads `def.pos()`,
    /// `MetaDataEvaluator.java:863-868`).
    pub fn set_go_to_pos_zero(&mut self, on: bool) {
        self.go_to_pos_zero = on;
    }

    /// Synthesized go-to entries carry a leading `file=` item with
    /// the error origin (the reference `addGoToDefinitionHelpFile`
    /// flag, `MetaDataEvaluator.java:35,46-50,859-864`). The Flex
    /// driver passes `!optimize` (`As3Compiler.java:678-679`) and
    /// the pure-ASC driver passes its debug flag
    /// (`Compiler.java:233`); entries are still synthesized only
    /// behind the position gate (`self.debug`, the reference
    /// `addGoToDefinitionHelpPosition` checks at
    /// `MetaDataEvaluator.java:606,684,810,833`).
    pub fn set_go_to_file(&mut self, on: bool) {
        self.go_to_file = on;
    }

    /// Definition position for a synthesized go-to entry.
    fn go_to_pos(&self, pos: usize) -> usize {
        if self.go_to_pos_zero { 0 } else { pos }
    }
}

/// Metadata table encode (mirrors `ByteCodeFactory.MetadataInfo`:
/// name, count, keys, values).
pub(super) fn encode_metadata(w: &mut ash_abc_core::reader::Writer, metadata: &[super::MetaRec]) {
    w.write_u30(metadata.len() as u32);
    for m in metadata {
        w.write_u30(m.name_idx);
        w.write_u30(m.keys.len() as u32);
        for k in &m.keys {
            w.write_u30(*k);
        }
        for v in &m.values {
            w.write_u30(*v);
        }
    }
}

/// Offset helper shared by trait sites (name-span byte offset).
pub(super) fn span_offset(span: Option<&ash_asc_parser::lexer::Span>) -> Option<usize> {
    span.map(|s| s.offset)
}

/// Explicit-constructor name offset of a class (for the debug
/// `__go_to_ctor_definition_help` entry); `None` without one.
pub(super) fn ctor_name_offset(class: &A::ClassDef) -> Option<usize> {
    class.members.iter().find_map(|m| match &m.kind {
        A::StmtKind::Function(f)
            if f.name.as_deref() == Some(class.name.as_str())
                && !f.is_getter
                && !f.is_setter
                && !f.attrs.has_modifier(A::Modifiers::STATIC) =>
        {
            span_offset(f.name_span.as_ref())
        }
        _ => None,
    })
}
