//! Debug info (`-compiler.debug`): `DebugFile`/`DebugLine`/`DebugLocal`
//! ops, mirroring the reference `ActionBlockEmitter` dirty model:
//! `setPosition` marks the line dirty only when it changes (called for
//! every node evaluation in Java via `checkFeature`), and
//! `flushDebugInfo` runs inside the Java op emitters — here the frame
//! flushes the line half before flushing ops mid-body, while the
//! file-dirty first flush stays at the emitter's explicit sites (they
//! own the filename pool entry). `DebugSlot` writes eagerly with the
//! current line as its extra — so a var declaration's slot lands
//! before the `DebugLine` flush of its init ops, and methods without a
//! prologue flush start with their slots.
//! MXML units map generated lines through `line_map`: an unmapped line
//! flush emits nothing and keeps the file-dirty flag pending, so the
//! `DebugFile` lands together with the first mapped `DebugLine` (the
//! script-init trailing flush is the one exception: it emits the file
//! alone).

use super::frame::Frame;
use crate::op::{OP_DEBUG, OP_DEBUGFILE, OP_DEBUGLINE};
use asc_frontend::ast as A;

/// `OP_debug` kind byte for locals (`DI_LOCAL` in Java).
const DI_LOCAL: u8 = 1;

impl super::Emitter<'_> {
    /// Emit `DebugFile`/`DebugLine`/`DebugLocal` ops (the reference
    /// `-compiler.debug` gate, distinct from the name-keeping `debug`).
    pub fn set_debug_ops(&mut self, on: bool) {
        self.debug_ops = on;
    }

    /// Verbatim `DebugFile` name (bare generated TextFile sources:
    /// loader/factory units keep their bare filename instead of the
    /// `<dir>;;<base>` reconstruction).
    pub fn set_debug_file_verbatim(&mut self, on: bool) {
        self.debug_file_verbatim = on;
    }

    /// Source-relative directory of the unit (`com/dir`, `""` for flat
    /// files): the reference `BytecodeEmitter.DebugFile` splice
    /// (`source.getRelativePath()`) that turns the absolutized file
    /// path into `<dir>;<rel>;<base>`.
    pub fn set_debug_relative_path(&mut self, rel: Option<String>) {
        self.debug_relative_path = rel;
    }

    /// Generated-line → original-line map (MXML units; `None` = identity).
    pub fn set_debug_line_map(&mut self, map: Option<Vec<Option<u32>>>) {
        self.line_map = map.map(std::sync::Arc::new);
    }

    /// A body frame carrying this emitter's debug gate + line map, so
    /// frame-level flushing-op flushes (`Frame::dbg_before_op`) agree
    /// with the emitter-side flush sites.
    pub(super) fn new_frame(&self, nparams: u32, is_void: bool) -> Frame {
        let mut fr = Frame::new(nparams, is_void);
        fr.dbg.ops_on = self.debug_ops;
        fr.dbg.line_map.clone_from(&self.line_map);
        // `StartMethod` does not reset `debug_linenum`: the carried
        // line persists across bodies (`ActionBlockEmitter.java:965-970`).
        fr.dbg.carried = self.dbg_carried_line;
        fr
    }

    /// 1-based line past the last source line (implicit-`iinit` position).
    pub fn set_source_eof_line(&mut self, line: Option<u32>) {
        self.source_eof_line = line;
    }

    /// Per-body debug state (mirrors `StartMethod`): the file is dirty and
    /// the entry line (function definition line, `0` = none) is current.
    pub(super) fn dbg_begin(&self, fr: &mut Frame, entry_line: u32, suppress: bool) {
        fr.dbg.line = -1;
        fr.dbg.dirty = false;
        fr.dbg.file_dirty = true;
        fr.dbg.suppress = suppress;
        self.dbg_set_line(fr, entry_line);
    }

    /// `setPosition`: dirty only on raw-line change (and only with
    /// `-debug`). The raw generated line is stored; mapping happens at
    /// flush time, so an unmapped statement still advances the current
    /// line (letting a later statement mapped to the same source line
    /// flush its own `DebugLine`).
    pub(super) fn dbg_set_line(&self, fr: &mut Frame, line: u32) {
        if !self.debug_ops || line == 0 {
            return;
        }
        let line = line as i32;
        if fr.dbg.line != line {
            fr.dbg.line = line;
            fr.dbg.dirty = true;
            // Real positions advance the carried `debug_linenum`
            // (pos-0 synthetic positions are ignored above, mirroring
            // `ActionBlockEmitter.setPosition:8480-8486`).
            if let Some(mapped) = self.dbg_map_line(line as u32) {
                fr.dbg.carried = Some(mapped);
            }
        }
    }

    /// `clearPositionInfo`: forget the line (ctor setup re-sets it, which
    /// is why the implicit `constructsuper` repeats the ctor line).
    pub(super) fn dbg_clear(&self, fr: &mut Frame) {
        if self.debug_ops {
            fr.dbg.line = -1;
            fr.dbg.dirty = false;
            fr.dbg.carried = None;
        }
    }

    /// Map a generated line to its debuggable original (`None` = skip).
    pub(super) fn dbg_map_line(&self, line: u32) -> Option<u32> {
        match &self.line_map {
            None => Some(line),
            Some(map) => map.get(line as usize).copied().flatten(),
        }
    }

    /// `flushDebugInfo`: pending `DebugFile` + `DebugLine` at this point.
    /// An unmapped current line (MXML boilerplate) emits nothing and
    /// keeps the file-dirty flag pending for the first mapped line.
    pub(super) fn dbg_flush(&mut self, fr: &mut Frame) {
        if !self.debug_ops || fr.dbg.suppress || !fr.dbg.dirty || fr.dbg.line < 0 {
            return;
        }
        fr.dbg.dirty = false;
        let Some(line) = self.dbg_map_line(fr.dbg.line as u32) else {
            return;
        };
        if line == 0 {
            return;
        }
        self.dbg_emit_file_line(fr, line);
    }

    /// Trailing script-init flush: emits a pending `DebugFile` even when
    /// the current line is unmapped (the reference ends `$init` with a
    /// lone `DebugFile` for MXML units whose class line never mapped).
    pub(super) fn dbg_flush_final(&mut self, fr: &mut Frame) {
        if !self.debug_ops || fr.dbg.suppress || !fr.dbg.dirty || fr.dbg.line < 0 {
            return;
        }
        fr.dbg.dirty = false;
        if fr.dbg.file_dirty {
            fr.dbg.file_dirty = false;
            let idx = self.debug_file_idx();
            fr.asm.u8(OP_DEBUGFILE);
            fr.asm.u30(idx);
        }
        if let Some(line) = self.dbg_map_line(fr.dbg.line as u32)
            && line > 0
        {
            fr.asm.u8(OP_DEBUGLINE);
            fr.asm.u30(line);
        }
    }

    fn dbg_emit_file_line(&mut self, fr: &mut Frame, line: u32) {
        if fr.dbg.file_dirty {
            fr.dbg.file_dirty = false;
            let idx = self.debug_file_idx();
            fr.asm.u8(OP_DEBUGFILE);
            fr.asm.u30(idx);
        }
        fr.asm.u8(OP_DEBUGLINE);
        fr.asm.u30(line);
    }

    /// `DebugSlot` (no flush): `0xef`, kind `DI_LOCAL`, name, slot, line.
    /// The extra is the carried `debug_linenum` at definition time
    /// (`ActionBlockEmitter.java:923-929`): a synthetic (pos 0)
    /// binding has no line of its own and takes the carried line;
    /// a real binding's own mapped line is what `setPosition` just
    /// carried in, so both paths agree there.
    pub(super) fn dbg_slot(&mut self, fr: &mut Frame, name: &str, slot: u32, line: u32) {
        if !self.debug_ops {
            return;
        }
        let resolved = if line == 0 {
            fr.dbg.carried
        } else {
            self.dbg_map_line(line)
        };
        let Some(line) = resolved else {
            return;
        };
        if line == 0 {
            return;
        }
        let idx = self.pool.string(name);
        fr.asm.u8(OP_DEBUG);
        fr.asm.u8(DI_LOCAL);
        fr.asm.u30(idx);
        fr.asm.u8(slot as u8);
        fr.asm.u30(line);
    }

    /// Activation-object slot (`{internal}$0` / `anonymous$<n>`): emitted
    /// right after the activation prologue, its slot byte is the temp
    /// register's var index (register − 1).
    pub(super) fn dbg_this_slot(&mut self, fr: &mut Frame, name: &str) {
        if !self.debug_ops {
            return;
        }
        let Some(reg) = fr.activation else { return };
        let line = fr.dbg.line.max(0) as u32;
        self.dbg_slot(fr, name, reg - 1, line);
    }

    /// Parameter slots (var indices `0..n`, `...rest` included) with the
    /// function line as extra — emitted after prologue/defaults (and the
    /// activation param copy in activation mode), before the body.
    pub(super) fn dbg_param_slots(&mut self, fr: &mut Frame, params: &[A::Param]) {
        if !self.debug_ops {
            return;
        }
        let line = fr.dbg.line.max(0) as u32;
        for (i, p) in params.iter().enumerate() {
            self.dbg_slot(fr, &p.name, i as u32, line);
        }
    }

    /// List-level `DebugLocal`s for one statement list (register mode):
    /// direct `var` bindings, `for`-init / `for-in` vars of list items,
    /// and bare-block items (dissolved), in source order. Guarded by
    /// binding span so lists codegen'd twice (finally) emit them once.
    pub(super) fn dbg_list_slots(&mut self, fr: &mut Frame, stmts: &[A::Stmt]) {
        if !self.debug_ops || fr.needs_activation {
            return;
        }
        for s in stmts {
            self.dbg_list_slots_stmt(fr, s);
        }
    }

    fn dbg_list_slots_stmt(&mut self, fr: &mut Frame, stmt: &A::Stmt) {
        match stmt {
            A::Stmt::Var(v)
            | A::Stmt::For {
                init: Some(A::ForInit::Var(v)),
                ..
            }
            | A::Stmt::ForIn {
                binding: A::ForInBinding::Var(v),
                ..
            } => {
                for b in &v.bindings {
                    self.dbg_binding_slot(fr, b);
                }
            }
            A::Stmt::Block(ss) => self.dbg_list_slots(fr, ss),
            A::Stmt::Labeled { body, .. } => self.dbg_list_slots_stmt(fr, body),
            _ => {}
        }
    }

    /// One binding's `DebugLocal` (no-op outside register mode, for
    /// already-emitted bindings, and for names with no register).
    pub(super) fn dbg_binding_slot(&mut self, fr: &mut Frame, b: &A::VarBinding) {
        if !self.debug_ops || fr.needs_activation {
            return;
        }
        if !fr.dbg.slot_keys.insert(b.span.offset) {
            return;
        }
        let Some(&reg) = fr.locals.get(&b.name) else {
            return;
        };
        self.dbg_set_line(fr, b.span.line);
        self.dbg_slot(fr, &b.name, reg - 1, b.span.line);
    }

    fn debug_file_idx(&mut self) -> u32 {
        if self.debug_file.is_none() {
            let name = if self.debug_file_verbatim {
                self.source_name.as_deref().map_or_else(String::new, |src| {
                    src.rsplit(['/', '\\']).next().unwrap_or(src).to_string()
                })
            } else {
                build_debug_file_name(
                    self.source_name.as_deref(),
                    self.debug_relative_path.as_deref(),
                )
            };
            self.debug_file = Some(name);
        }
        let name = self.debug_file.clone().unwrap_or_default();
        self.pool.string(&name)
    }
}

/// `DebugFile` operand: the absolutized source path reshaped the way
/// Flex `BytecodeEmitter.DebugFile` does — flat files become
/// `<dir>;;<base>`, while a sourcepath-relative directory (`rel`,
/// `source.getRelativePath()`) is spliced in as `<dir>;<rel>;<base>`
/// (the last `rel` occurrence at or before the final separator is
/// `;`-delimited; `BytecodeEmitter.java:146-174`).
fn build_debug_file_name(src: Option<&str>, relative_path: Option<&str>) -> String {
    let Some(src) = src else {
        return String::new();
    };
    let path = std::path::Path::new(src);
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        match std::env::current_dir() {
            Ok(cwd) => cwd.join(path),
            Err(_) => path.to_path_buf(),
        }
    };
    let abs: std::path::PathBuf = abs
        .components()
        .filter(|part| !matches!(part, std::path::Component::CurDir))
        .collect();
    // Reproducible builds (FLEX-8): a source under the working
    // directory is named relative to it (`./…`), never with the
    // machine's absolute cwd — the same inputs compiled from a
    // different checkout path must yield identical ABC bytes. The
    // reference absolutizes (masked `ABC-DEBUG-PATH`); sources
    // outside the cwd keep their absolute form.
    let s = abs.to_string_lossy();
    let s = match std::env::current_dir() {
        Ok(cwd) => {
            let cwd: std::path::PathBuf = cwd
                .components()
                .filter(|part| !matches!(part, std::path::Component::CurDir))
                .collect();
            let cwd = cwd.to_string_lossy();
            match s.strip_prefix(cwd.as_ref()) {
                Some(rest) if rest.starts_with('/') => format!(".{rest}"),
                _ => s.into_owned(),
            }
        }
        Err(_) => s.into_owned(),
    };
    let s: &str = &s;
    if let Some(rel) = relative_path.filter(|rel| !rel.is_empty()) {
        let upto = s.rfind('/').unwrap_or(s.len());
        if let Some(index) = s[..upto].rfind(rel)
            && index > 0
        {
            return format!(
                "{};{};{}",
                &s[..index - 1],
                rel,
                &s[index + rel.len() + 1..]
            );
        }
    }
    match s.rfind('/') {
        Some(i) => format!("{};;{}", &s[..i], &s[i + 1..]),
        None => s.to_owned(),
    }
}

/// The `setPosition` line for a statement (its first token's line).
#[must_use]
pub(super) fn stmt_line(stmt: &A::Stmt) -> Option<u32> {
    let line = match stmt {
        A::Stmt::Block(_)
        | A::Stmt::Empty
        | A::Stmt::Import(_)
        | A::Stmt::Include(_)
        | A::Stmt::UseNamespace { .. }
        | A::Stmt::UsePragma(_)
        | A::Stmt::BinaryDef(_)
        | A::Stmt::Error(_) => None,
        A::Stmt::Expr(e) | A::Stmt::Throw(e) | A::Stmt::DefaultXmlNamespace(e) => Some(e.span.line),
        A::Stmt::Var(v) => Some(v.bindings.first().map_or(v.span.line, |b| b.span.line)),
        A::Stmt::Function(f) => Some(f.name_span.map_or(f.span.line, |s| s.line)),
        A::Stmt::Class(c) => Some(c.name_span.map_or(c.span.line, |s| s.line)),
        A::Stmt::Interface(i) => Some(i.name_span.map_or(i.span.line, |s| s.line)),
        A::Stmt::NamespaceDef { span, .. }
        | A::Stmt::Return { span, .. }
        | A::Stmt::Break { span, .. }
        | A::Stmt::Continue { span, .. }
        | A::Stmt::SuperCall { span, .. } => Some(span.line),
        A::Stmt::If { cond, .. } | A::Stmt::While { cond, .. } => Some(cond.span.line),
        A::Stmt::DoWhile { body, .. }
        | A::Stmt::Try { body, .. }
        | A::Stmt::Labeled { body, .. } => stmt_line(body),
        A::Stmt::For { init, cond, .. } => match init {
            Some(A::ForInit::Var(v)) => {
                Some(v.bindings.first().map_or(v.span.line, |b| b.span.line))
            }
            Some(A::ForInit::Expr(e)) => Some(e.span.line),
            None => cond.as_ref().map(|e| e.span.line),
        },
        A::Stmt::ForIn { binding, .. } => match binding {
            A::ForInBinding::Var(v) => {
                Some(v.bindings.first().map_or(v.span.line, |b| b.span.line))
            }
            A::ForInBinding::Expr(e) => Some(e.span.line),
        },
        A::Stmt::Switch { scrutinee, .. } => Some(scrutinee.span.line),
        A::Stmt::With { target, .. } => Some(target.span.line),
    };
    line.filter(|&l| l > 0)
}
