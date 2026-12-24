//! Driver entry points: [`Emitter`] construction, method-table helpers, one-shot emit + encode.
use super::decls::{encode_traits, number_const};
use super::pools::PoolBuilder;
use super::{
    BodyRec, CLASS_PROTECTED, ClassChainSource, EmitStats, ImportScope, METHOD_HAS_OPTIONAL,
    METHOD_HAS_PARAM_NAMES, METHOD_NEED_REST, MethodRec, Result,
};

use ash_abc_core::reader::Writer;
use ash_asc_parser::ast as A;
use std::collections::HashMap;
use std::collections::HashSet;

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
            body_order: Vec::new(),
            classes: Vec::new(),
            scripts: Vec::new(),
            pending_script_metadata: Vec::new(),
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
            cur_fn_user_ns: Vec::new(),
            script_slots: HashMap::new(),
            debug: false,
            debug_ops: false,
            go_to_pos_zero: false,
            go_to_file: false,
            dbg_carried_line: None,
            debug_file_verbatim: false,
            debug_relative_path: None,
            interface_first_dep: false,
            implements_entry_ordinal: 0,
            omit_trace: true,
            strict: true,
            user_namespaces: HashSet::new(),
            namespace_values: HashMap::new(),
            class_ns_defs: HashMap::new(),
            ns_var_kind_namespace: false,
            regions: Vec::new(),
            fn_depth: 0,
            placeholders: HashSet::new(),
            embed_css_asset: false,
            script_iface_alloc: false,
            script_allocates: false,
            cap_scopes: Vec::new(),
            dynamic_classes: HashSet::new(),
            source_name: None,
            line_map: None,
            debug_file: None,
            source_eof_line: None,
            anon_counter: 0,
            file_private_ns: None,
            file_private_rank: None,
            ext_classes: std::sync::Arc::default(),
            programmatic_generation: false,
            sticky_arguments: HashMap::new(),
            facts: None,
            active_facts: None,
            trace_lookups: std::cell::Cell::new(false),
            lookup_log: std::cell::RefCell::new(Vec::new()),
        }
    }

    pub(super) fn qname_public(&mut self, name: &str) -> u32 {
        self.pool.qname_public(name)
    }

    /// Compile-time constant (same shapes [`const_value`] accepts), pool-free.
    pub(super) fn is_const_literal(e: &A::Expr) -> bool {
        match &e.kind {
            A::ExprKind::Str(_) | A::ExprKind::Bool(_) | A::ExprKind::Null => true,
            A::ExprKind::Number(raw) => {
                let r = raw.trim();
                if let Some(hex) = r.strip_prefix("0x").or_else(|| r.strip_prefix("0X")) {
                    return u32::from_str_radix(hex, 16).is_ok();
                }
                if let Some(core) = super::decimal128::decimal_core(r) {
                    return super::decimal128::rep_for(core, false).is_some();
                }
                let r = super::decimal128::strip_double_suffix(r);
                let is_float = r.bytes().any(|b| matches!(b, b'.' | b'e' | b'E'));
                if !is_float {
                    return r.parse::<i32>().is_ok() || r.parse::<u32>().is_ok();
                }
                r.parse::<f64>().is_ok()
            }
            _ => false,
        }
    }

    /// Fold a constant number to `f64` (reference `use_Number` double defaults).
    fn const_f64(e: &A::Expr) -> Option<f64> {
        match &e.kind {
            A::ExprKind::Number(raw) => {
                let r = super::decimal128::strip_double_suffix(raw.trim());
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

    /// Constant-pool default `(pool_index, kind)`; kinds mirror
    /// `ByteCodeFactory.ConstantValue` (arithmetic folds to `Double`).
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

    /// Reserve a slot; [`Emitter::record_method`] fills it after the body.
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

    /// Fill a reserved method record (mirrors `FinishMethod`).
    pub(super) fn record_method(
        &mut self,
        idx: u32,
        debug_name: Option<&str>,
        return_type: Option<&A::TypeRef>,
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
        // Stripped (default release) mode carries no `arg_names` strings.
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

    pub(super) fn store_method_record(&mut self, method_idx: u32, body: BodyRec) {
        self.body_order.push(method_idx);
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
        // Facts supplied for this program drive its import/class
        // tables (consumed once, cleared even on emission error).
        self.active_facts = self.facts.take();
        self.collect_same_file(prog);
        self.compute_sticky_arguments(prog);
        let stats = self.emit_indexed(prog);
        self.active_facts = None;
        let stats = stats?;
        self.chain_src = None;
        Ok(stats)
    }

    /// Encode the accumulated tables as one ABC image.
    #[must_use]
    pub fn finish(mut self) -> Vec<u8> {
        let pool = std::mem::replace(&mut self.pool, PoolBuilder::new()).finish();
        let mut w = Writer::new();
        // Minor 17 iff a decimal pool section is present
        // (mirrors Java `MINORwithDECIMAL` selection,
        // `ActionBlockEmitter.java:135`).
        w.write_u16(if pool.decimals.is_some() { 17 } else { 16 });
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

        super::metadata::encode_metadata(&mut w, &self.metadata);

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

        let bodies: Vec<&BodyRec> = self
            .body_order
            .iter()
            .filter_map(|&i| self.bodies[i as usize].as_ref())
            .collect();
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

        w.into_bytes()
    }
}

impl Default for super::Emitter<'_> {
    fn default() -> Self {
        Self::new()
    }
}
