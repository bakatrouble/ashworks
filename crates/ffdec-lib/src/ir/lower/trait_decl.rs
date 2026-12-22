// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trait slot/const lowering: the ABC trait resolution of
//! the old slot/const token builder (name, modifiers, type,
//! initializer kind), producing `Var`/`NamespaceDef`
//! statements. Function-valued script initializers (rebuilt
//! function literals in the old builder) keep the raw-text
//! fallback.

use ash_abc_core::structured::{Abc, Trait};
use ash_ast::as3::ast::{self as ast};
use ash_ids::Symbol;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::Lower;
use super::decl::{attrs_of, metadata_of};
use super::names;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::types::traits::trait_convert::decl_tokens::common::{
    metadata_entries, modifiers_string,
};
use crate::flash::abc::types::traits::trait_convert::value_kind::{
    is_namespace_value_kind, value_kind_as_string,
};
use crate::graph::dotted_chain::DottedChain;
use crate::ir::names::PrintCtx;
use crate::ir::{ExprKind, Stmt};

/// Arguments for [`slot_const_stmt`].
struct SlotConstStmtArgs<'a1, 'a2, 'a3, 'a4, 'a5> {
    pub whole: &'a1 Stmt,
    pub abc: &'a2 Rc<Abc>,
    pub trait_: &'a3 Trait,
    pub value: Option<&'a4 crate::ir::ExprRef>,
    pub is_static: bool,
    pub script_index: i32,
    pub class_index: i32,
    pub fqn: &'a5 [DottedChain],
}

impl Lower<'_> {
    /// Trait slot/const statement (`var`/`const`/`namespace`
    /// declaration), mirroring `slot_const_stmt_tokens`.
    pub(super) fn trait_slot_const_stmt(&self, whole: &Stmt) -> ast::Stmt {
        let Stmt::TraitSlotConst {
            trait_,
            value,
            is_static,
            script_index,
            class_index,
            fqn_snapshot,
            ..
        } = whole
        else {
            return self.raw_stmt(whole);
        };
        let Some(abc) = self.ctx().abc.clone() else {
            // The token builder renders nothing without an ABC.
            return ast::Stmt::new(ast::StmtKind::Empty);
        };
        let fqn: &[DottedChain] = fqn_snapshot
            .as_ref()
            .map_or(self.ctx().fully_qualified_names.as_slice(), |s| {
                s.as_slice()
            });
        self.slot_const_stmt(&SlotConstStmtArgs {
            whole,
            abc: &abc,
            trait_,
            value: value.as_ref(),
            is_static: *is_static,
            script_index: *script_index,
            class_index: *class_index,
            fqn,
        })
    }

    fn slot_const_stmt(&self, args: &SlotConstStmtArgs<'_, '_, '_, '_, '_>) -> ast::Stmt {
        let SlotConstStmtArgs {
            whole,
            abc,
            trait_,
            value,
            is_static,
            script_index,
            class_index,
            fqn,
        } = *args;
        let pool = Avm2ConstantPool::new(abc.clone());
        let name_index = i32::try_from(trait_.name).unwrap_or(0);
        let hide_skin_parts = is_static
            && trait_.tag() == 0
            && pool.multiname_get_name(name_index, &HashSet::new(), &[], true, true)
                == "_skinParts"
            && pool.multiname_simple_namespace_kind(name_index) == 5;
        if hide_skin_parts {
            return ast::Stmt::new(ast::StmtKind::Empty);
        }
        let mut show_modifier = true;
        if class_index == -1 {
            let ns_index = pool.multiname_namespace_index(name_index);
            if ns_index == 0 {
                show_modifier = false;
            } else {
                let kind = pool.namespace_kind(ns_index);
                if kind != 22 && kind != 23 {
                    show_modifier = false;
                }
            }
        }
        let inside_interface = class_index > -1
            && abc
                .instances
                .get(usize::try_from(class_index).unwrap_or(usize::MAX))
                .is_some_and(|instance| instance.flags & 0x04 != 0);
        let mods = if show_modifier {
            modifiers_string(
                abc,
                &pool,
                trait_,
                is_static,
                inside_interface,
                class_index,
                script_index,
            )
        } else {
            String::new()
        };
        // Function-valued initializers are rebuilt function
        // literals by the old builder; keep raw text.
        if matches!(value.map(|v| &v.kind), Some(ExprKind::FunctionRef { .. })) {
            return self.raw_stmt(whole);
        }
        let is_namespace_decl =
            is_namespace_value_kind(trait_.value_kind) && trait_.type_or_target == 0;
        let plain_name = pool.multiname_get_name(name_index, &HashSet::new(), &[], false, true);
        let has_namespace_value = trait_.value_kind == 0x08
            && pool.namespace_kind(i32::try_from(trait_.value).unwrap_or(0)) == 23;
        let has_value = value.is_some() || (trait_.value_kind != 0 && !has_namespace_value);
        let init = self.slot_init(abc, &pool, trait_, value, has_value, fqn);
        let metadata = metadata_of(&metadata_entries(abc, &pool, trait_));
        if is_namespace_decl {
            return ast::Stmt::new(ast::StmtKind::NamespaceDef {
                attrs: attrs_of(&mods),
                metadata,
                name: Symbol::intern(&plain_name),
                name_span: None,
                value: init,
                is_config: false,
                span: ash_ast::as3::Span::ZERO,
            });
        }
        let ty = slot_type(&pool, trait_, fqn);
        let binding = ast::VarBinding::new(Symbol::intern(&plain_name))
            .with_type(Some(ty))
            .with_init(init);
        ast::Stmt::new(ast::StmtKind::Var(
            ast::VarDef::new(trait_.tag() == 6, vec![binding])
                .with_attrs(attrs_of(&mods))
                .with_metadata(metadata),
        ))
    }

    /// Initializer expression: the assigned IR value under a
    /// fresh empty naming context (as the old builder renders
    /// it), else the ABC constant value as raw text.
    fn slot_init(
        &self,
        abc: &Rc<Abc>,
        pool: &Avm2ConstantPool,
        trait_: &Trait,
        value: Option<&crate::ir::ExprRef>,
        has_value: bool,
        fqn: &[DottedChain],
    ) -> Option<ast::Expr> {
        if let Some(v) = value {
            let ictx = PrintCtx {
                reg_names: HashMap::new(),
                has_abc: true,
                dialect: crate::ir::Dialect::As3,
                temp_declarations: HashSet::new(),
                abc: Some(abc.clone()),
                abc_index: self.ctx().abc_index.clone(),
                fully_qualified_names: fqn.to_vec(),
                swf_version: self.ctx().swf_version,
            };
            return Some(Lower::new(&ictx).expr(v));
        }
        has_value.then(|| {
            ast::Expr::spanless(ast::ExprKind::RawText(value_kind_as_string(
                pool,
                abc,
                trait_.value,
                trait_.value_kind,
            )))
        })
    }
}

/// Declared type of a slot/const trait (`*` when untyped).
fn slot_type(pool: &Avm2ConstantPool, trait_: &Trait, fqn: &[DottedChain]) -> ast::TypeRef {
    if trait_.type_or_target == 0 {
        names::type_ref("*")
    } else {
        names::type_ref(&pool.multiname_get_name(
            i32::try_from(trait_.type_or_target).unwrap_or(0),
            &HashSet::new(),
            fqn,
            false,
            true,
        ))
    }
}
