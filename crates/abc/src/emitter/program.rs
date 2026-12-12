//! Driver entry points: [`Emitter`] construction, method-table helpers, one-shot emit + encode.

use super::decls::{encode_traits, number_const};
use super::pools::PoolBuilder;
use super::{
    BodyRec, CLASS_PROTECTED, ClassChainSource, EmitStats, ImportScope, METHOD_HAS_OPTIONAL,
    METHOD_HAS_PARAM_NAMES, METHOD_NEED_REST, MetaRec, MethodRec, Result,
};

/// Metadata table in first-reference order (mirrors
/// `ByteCodeFactory.MetadataInfo`: name, count, keys, values).
fn encode_metadata(w: &mut Writer, metadata: &[MetaRec]) {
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
use crate::reader::Writer;
use asc_frontend::ast as A;
use std::collections::HashMap;
use std::collections::HashSet;

#[allow(
    clippy::elidable_lifetime_names,
    reason = "the 'a ties `chains` to `chain_src`; eliding breaks that assignment"
)]
impl<'a> super::Emitter<'a> {
    #[must_use]
    pub fn new() -> Self {
        Self {
            pool: PoolBuilder::new(),
            methods: Vec::new(),
            metadata: Vec::new(),
            metadata_map: HashMap::new(),
            strip_embed: false,
            bodies: Vec::new(),
            classes: Vec::new(),
            scripts: Vec::new(),
            chain_src: None,
            same_file: HashMap::new(),
            same_file_bases: HashMap::new(),
            same_file_members: HashMap::new(),
            same_file_interfaces: HashSet::new(),
            same_file_iface_bases: HashMap::new(),
            imports: ImportScope::default(),
            cur_members: Vec::new(),
            cur_class: None,
            cur_static: false,
            script_slots: HashMap::new(),
            debug: false,
            debug_ops: false,
            omit_trace: true,
            user_namespaces: HashSet::new(),
            namespace_values: HashMap::new(),
            class_ns_defs: HashMap::new(),
            ns_var_kind_namespace: false,
            regions: Vec::new(),
            fn_depth: 0,
            placeholders: HashSet::new(),
            cap_scopes: Vec::new(),
            dynamic_classes: HashSet::new(),
            source_name: None,
            line_map: None,
            debug_file: None,
            source_eof_line: None,
            anon_counter: 0,
            file_private_ns: None,
            ext_classes: super::ExternalClasses::default(),
        }
    }

    pub(super) fn qname_public(&mut self, name: &str) -> u32 {
        self.pool.qname_public(name)
    }

    /// Whether `e` is a compile-time constant (same shapes [`const_value`]
    /// accepts) without touching the pool. Gates trait-default-only vs
    /// body-init emission before codegen starts interning entries.
    pub(super) fn is_const_literal(e: &A::Expr) -> bool {
        match &e.kind {
            A::ExprKind::Str(_) | A::ExprKind::Bool(_) | A::ExprKind::Null => true,
            A::ExprKind::Number(raw) => {
                let r = raw.trim();
                if let Some(hex) = r.strip_prefix("0x").or_else(|| r.strip_prefix("0X")) {
                    return u32::from_str_radix(hex, 16).is_ok();
                }
                let is_float = r.bytes().any(|b| matches!(b, b'.' | b'e' | b'E'));
                if !is_float {
                    return r.parse::<i32>().is_ok() || r.parse::<u32>().is_ok();
                }
                r.parse::<f64>().is_ok()
            }
            _ => false,
        }
    }

    /// Fold a constant number expression to `f64` (literals, including
    /// hex, plus nested `+ - * / %`): mirrors the reference
    /// `use_Number` evaluation that yields `double` defaults.
    fn const_f64(e: &A::Expr) -> Option<f64> {
        match &e.kind {
            A::ExprKind::Number(raw) => {
                let r = raw.trim();
                if let Some(hex) = r.strip_prefix("0x").or_else(|| r.strip_prefix("0X")) {
                    return u32::from_str_radix(hex, 16).ok().map(f64::from);
                }
                if let Ok(v) = r.parse::<i32>() {
                    return Some(f64::from(v));
                }
                if let Ok(v) = r.parse::<u32>() {
                    return Some(f64::from(v));
                }
                r.parse::<f64>().ok()
            }
            A::ExprKind::Binary { op, left, right }
                if matches!(
                    op,
                    A::BinOp::Add | A::BinOp::Sub | A::BinOp::Mul | A::BinOp::Div | A::BinOp::Mod
                ) =>
            {
                let l = Self::const_f64(left)?;
                let r = Self::const_f64(right)?;
                Some(match op {
                    A::BinOp::Add => l + r,
                    A::BinOp::Sub => l - r,
                    A::BinOp::Mul => l * r,
                    A::BinOp::Div => l / r,
                    _ => l % r,
                })
            }
            _ => None,
        }
    }

    /// Constant-pool default for slot initializers and optional params:
    /// `(pool_index, constant_kind)`; `None` when not a simple literal.
    /// Kinds mirror `ByteCodeFactory.ConstantValue`. Arithmetic defaults
    /// (`1 + 2`) fold to `Double` (`ConstantEvaluator` evaluates
    /// `+ - * / %` under `use_Number` as `double`, es4 off): the
    /// reference stores `3.0`, not `Int 3`.
    pub(super) fn const_value(&mut self, e: &A::Expr) -> Option<(u32, u8)> {
        match &e.kind {
            A::ExprKind::Str(s) => Some((self.pool.string(s), 0x01)),
            A::ExprKind::Number(raw) => number_const(self, raw),
            // Bool/null defaults carry the kind byte itself as the
            // (nonzero) value index, mirroring the reference encoder.
            A::ExprKind::Bool(true) => Some((0x0b, 0x0b)),
            A::ExprKind::Bool(false) => Some((0x0a, 0x0a)),
            A::ExprKind::Null => Some((0x0c, 0x0c)),
            A::ExprKind::Binary { op, left, right }
                if matches!(
                    op,
                    A::BinOp::Add | A::BinOp::Sub | A::BinOp::Mul | A::BinOp::Div | A::BinOp::Mod
                ) =>
            {
                let l = Self::const_f64(left)?;
                let r = Self::const_f64(right)?;
                let d = match op {
                    A::BinOp::Add => l + r,
                    A::BinOp::Sub => l - r,
                    A::BinOp::Mul => l * r,
                    A::BinOp::Div => l / r,
                    _ => l % r,
                };
                Some((self.pool.double_bits(d.to_bits()), 0x06))
            }
            _ => None,
        }
    }

    /// Reserve a method-table slot; the record is filled by
    /// [`Emitter::record_method`] after the body is built (pool order:
    /// body multinames precede signature/debug strings, mirroring
    /// `StartMethod` … `FinishMethod`).
    pub(super) fn reserve_method(&mut self) -> u32 {
        let idx = self.methods.len() as u32;
        self.methods.push(MethodRec {
            param_types: Vec::new(),
            return_type: 0,
            name_idx: 0,
            flags: 0,
            optional: Vec::new(),
            param_names: Vec::new(),
        });
        self.bodies.push(None);
        idx
    }

    /// Fill a reserved method record: debug leftover (unless `debug_empty`),
    /// return type, per-param types/defaults, then param names. Mirrors
    /// `FinishMethod`: `debug_name`, `return_type`, then per-slot
    /// `(type, default)`, then `arg_names`.
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors FinishMethod's (debug_name, return_type, params, flags, names) parameter block"
    )]
    pub(super) fn record_method(
        &mut self,
        idx: u32,
        debug_name: Option<&str>,
        return_type: Option<&A::TypeExpression>,
        params: &[A::Param],
        mut flags: u8,
        has_param_names: bool,
    ) {
        // The reference keeps the `FinishMethod` leftover as the method's
        // name index (even though the VM ignores it); `None` stays 0.
        // Stripped (default release) mode keeps only the `""` residue the
        // reference always carries; other names stay `0`.
        let name_idx = match debug_name {
            Some(name) if self.debug || name.is_empty() => self.pool.string(name),
            // Anonymous functions record the `""` residue in debug mode
            // (their `FinishMethod` debug name is empty), stripped to 0
            // in release output like every other debug name.
            None if self.debug => self.pool.string(""),
            _ => 0,
        };
        let ret = self.return_type_to_mn(return_type);
        let mut param_types = Vec::new();
        let mut optional: Vec<(u32, u8)> = Vec::new();
        let mut seen_default = false;
        for (i, p) in params.iter().enumerate() {
            if p.rest {
                // `...rest` takes a register but no `MethodInfo` slot:
                // no param type, no optional entry, no param name (the
                // reference `MethodInfo` counts only the fixed params).
                // The flag marks the last register as the rest array.
                flags |= METHOD_NEED_REST;
                continue;
            }
            // A parameter name repeated later in the list (`(a:int, a:int)`)
            // records as `*` in the reference; the later copy keeps its type.
            let shadowed = params[i + 1..].iter().any(|q| q.name == p.name);
            let ty = match &p.ty {
                Some(t) if !shadowed => self.type_to_mn(t),
                _ => 0,
            };
            param_types.push(ty);
            match &p.default {
                Some(e) => {
                    seen_default = true;
                    optional.push(self.const_value(e).unwrap_or((0, 0x00)));
                }
                None => {
                    if seen_default {
                        // Non-trailing gap (invalid AS3, tolerated): pad.
                        optional.push((0, 0x00));
                    }
                }
            }
        }
        if seen_default {
            flags |= METHOD_HAS_OPTIONAL;
        }
        let mut param_names = Vec::new();
        // Stripped (default release) mode carries no `arg_names` (the
        // blessed binary-SDK ABCs have the flag clear and no name strings).
        if has_param_names && self.debug {
            flags |= METHOD_HAS_PARAM_NAMES;
            for p in params {
                if p.rest {
                    // No `MethodInfo` slot, but the reference still
                    // interns the name (the pool keeps `rest`).
                    self.pool.string(&p.name);
                    continue;
                }
                param_names.push(self.pool.string(&p.name));
            }
        }
        let m = &mut self.methods[idx as usize];
        m.name_idx = name_idx;
        m.param_types = param_types;
        m.return_type = ret;
        m.flags = flags;
        m.optional = optional;
        m.param_names = param_names;
    }

    pub(super) fn set_body(&mut self, method_idx: u32, body: BodyRec) {
        self.bodies[method_idx as usize] = Some(body);
    }

    /// Emit a whole `asc-frontend` program; call [`Emitter::finish`] after.
    pub fn emit_program(&mut self, prog: &A::Program) -> Result<EmitStats> {
        self.emit_program_with(prog, None)
    }

    /// Emit with an external base-chain source (see [`ClassChainSource`];
    /// `None` falls back to the same-file walk, then to the direct base).
    pub fn emit_program_with(
        &mut self,
        prog: &A::Program,
        chains: Option<&'a dyn ClassChainSource>,
    ) -> Result<EmitStats> {
        self.chain_src = chains;
        self.collect_same_file(prog);
        let stats = self.emit_indexed(prog)?;
        self.chain_src = None;
        Ok(stats)
    }

    /// Encode the accumulated tables as one ABC image.
    #[must_use]
    pub fn finish(mut self) -> Vec<u8> {
        let pool = std::mem::replace(&mut self.pool, PoolBuilder::new()).finish();
        let mut w = Writer::new();
        w.write_u16(16);
        w.write_u16(46);
        pool.encode(&mut w);

        w.write_u30(self.methods.len() as u32);
        for m in &self.methods {
            w.write_u30(m.param_types.len() as u32);
            w.write_u30(m.return_type);
            for p in &m.param_types {
                w.write_u30(*p);
            }
            w.write_u30(m.name_idx);
            w.write_u8(m.flags);
            if m.flags & METHOD_HAS_OPTIONAL != 0 {
                w.write_u30(m.optional.len() as u32);
                for (v, k) in &m.optional {
                    w.write_u30(*v);
                    w.write_u8(*k);
                }
            }
            if m.flags & METHOD_HAS_PARAM_NAMES != 0 {
                for n in &m.param_names {
                    w.write_u30(*n);
                }
            }
        }

        encode_metadata(&mut w, &self.metadata);

        w.write_u30(self.classes.len() as u32);
        for c in &self.classes {
            w.write_u30(c.name_idx);
            w.write_u30(c.super_idx);
            w.write_u8(c.flags);
            if c.flags & CLASS_PROTECTED != 0 {
                w.write_u30(c.protected_ns);
            }
            w.write_u30(c.interfaces.len() as u32);
            for i in &c.interfaces {
                w.write_u30(*i);
            }
            w.write_u30(c.iinit);
            encode_traits(&mut w, &c.itraits);
        }
        for c in &self.classes {
            w.write_u30(c.cinit);
            encode_traits(&mut w, &c.ctraits);
        }

        w.write_u30(self.scripts.len() as u32);
        for s in &self.scripts {
            w.write_u30(s.init);
            encode_traits(&mut w, &s.traits);
        }

        let bodies: Vec<&BodyRec> = self.bodies.iter().flatten().collect();
        w.write_u30(bodies.len() as u32);
        for b in bodies {
            w.write_u30(b.method_idx);
            w.write_u30(b.max_stack);
            w.write_u30(b.num_locals);
            w.write_u30(b.init_scope);
            w.write_u30(b.max_scope);
            w.write_u30(b.code.len() as u32);
            w.write_bytes(&b.code);
            w.write_u30(b.exceptions.len() as u32);
            for e in &b.exceptions {
                w.write_u30(e.from);
                w.write_u30(e.to);
                w.write_u30(e.target);
                w.write_u30(e.type_idx);
                w.write_u30(e.var_idx);
            }
            // Activation traits: named nested functions (catch vars live
            // in registers).
            encode_traits(&mut w, &b.traits);
        }

        w.into_inner()
    }
}

impl Default for super::Emitter<'_> {
    fn default() -> Self {
        Self::new()
    }
}
