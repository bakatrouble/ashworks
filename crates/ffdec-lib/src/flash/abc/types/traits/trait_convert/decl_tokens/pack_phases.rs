// SPDX-License-Identifier: LGPL-3.0-or-later
//! Phase drains of `pack::script_pack_stmts` (split
//! out for the 400-line layout limit).

use std::rc::Rc;

use ash_abc_core::structured::Trait;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::flash::abc::types::traits::trait_convert::decl_tokens::class::{
    TraitDeclStmtInputs, TraitDeclStmtOutputs,
};
use crate::flash::abc::types::traits::trait_convert::script_pack::{
    ScriptPack, is_package_kind, simple_kind,
};
use crate::flash::abc::types::traits::trait_convert::write_imports::args::{
    BuildImportsInputs, BuildImportsOutputs,
};
use crate::flash::abc::types::traits::trait_convert::write_imports::build_imports;
use crate::graph::dotted_chain::DottedChain;
use crate::ir::Stmt;

use super::super::namespaces::GeneratedNamespaces;
use super::class::trait_decl_stmt;
use super::pack::{directive_stmts, packaged_trait_stmt};

/// Shared borrowed state of the `script_pack_stmts`
/// phases.
pub(super) struct PackStmtsCtx<'a> {
    pub(super) pack: &'a ScriptPack,
    pub(super) abc: &'a Rc<ash_abc_core::structured::Abc>,
    pub(super) abc_index: &'a AbcIndexing,
    pub(super) pool: &'a Avm2ConstantPool,
    pub(super) convert_data: &'a mut ConvertData,
    pub(super) swf_version: i32,
    pub(super) generated: &'a mut GeneratedNamespaces,
}

/// One trait declaration statement list (shared by the
/// trait-drain phases).
fn decl_one(ctx: &mut PackStmtsCtx, trait_: &Trait, fqn: &[DottedChain]) -> Vec<Stmt> {
    trait_decl_stmt(
        fqn,
        &TraitDeclStmtInputs {
            abc: ctx.abc,
            abc_index: ctx.abc_index,
            trait_,
            swf_version: ctx.swf_version,
            is_static: false,
            class_index: -1,
            script_index: ctx.pack.script_index,
            inside_interface: false,
        },
        &mut TraitDeclStmtOutputs {
            convert_data: ctx.convert_data,
            generated: ctx.generated,
        },
    )
}

/// Package-trait drain: removes package-kind traits from
/// `remaining`, appending their package statements.
pub(super) fn drain_packaged_traits(
    ctx: &mut PackStmtsCtx,
    remaining: &mut Vec<Trait>,
    fqn: &mut Vec<DottedChain>,
    out: &mut Vec<Stmt>,
) {
    let mut index = 0_usize;
    while index < remaining.len() {
        if !is_package_kind(simple_kind(ctx.pool, &remaining[index])) {
            index += 1;
            continue;
        }
        let trait_ = remaining.remove(index);
        if let Some(stmt) = packaged_trait_stmt(
            ctx.pack,
            ctx.abc_index,
            &trait_,
            ctx.convert_data,
            ctx.swf_version,
            fqn,
            ctx.generated,
        ) {
            out.push(stmt);
        }
    }
}

/// Import/use directives for the non-package remainder.
pub(super) fn pack_directives(
    ctx: &mut PackStmtsCtx,
    script: &ash_abc_core::structured::Script,
    remaining: &[Trait],
    prints_sinit: bool,
    fqn: &mut Vec<DottedChain>,
    out: &mut Vec<Stmt>,
) {
    let needs_sinit_deps = prints_sinit
        || remaining
            .iter()
            .any(|trait_| trait_.tag() == 0 || trait_.tag() == 6);
    if !remaining.is_empty() || prints_sinit {
        let method_index = if needs_sinit_deps {
            i32::try_from(script.init_method).unwrap_or(-1)
        } else {
            -1
        };
        let block = build_imports(
            &BuildImportsInputs {
                abc: ctx.abc,
                abc_index: ctx.abc_index,
                traits: remaining,
                method_index,
                script_index: ctx.pack.script_index,
                class_index: -1,
                is_static: true,
                ignore_package: None,
            },
            &mut BuildImportsOutputs {
                fully_qualified_names: fqn,
                generated: ctx.generated,
            },
        );
        out.extend(directive_stmts(&block));
    }
}

/// Non-package trait drain: removes class/interface
/// traits from `remaining`.
pub(super) fn drain_decl_traits(
    ctx: &mut PackStmtsCtx,
    remaining: &mut Vec<Trait>,
    fqn: &mut [DottedChain],
    out: &mut Vec<Stmt>,
) {
    let mut index = 0_usize;
    while index < remaining.len() {
        if remaining[index].tag() == 0 || remaining[index].tag() == 6 {
            index += 1;
            continue;
        }
        let trait_ = remaining.remove(index);
        out.extend(decl_one(ctx, &trait_, fqn));
    }
}

/// Leftover traits (assigned ones skipped): package
/// statements or declarations.
pub(super) fn finish_remaining_traits(
    ctx: &mut PackStmtsCtx,
    remaining: &[Trait],
    fqn: &mut Vec<DottedChain>,
    out: &mut Vec<Stmt>,
) {
    for trait_ in remaining {
        if ctx.convert_data.has_assigned_value(&TraitKey::of(trait_)) {
            continue;
        }
        if is_package_kind(simple_kind(ctx.pool, trait_)) {
            if let Some(stmt) = packaged_trait_stmt(
                ctx.pack,
                ctx.abc_index,
                trait_,
                ctx.convert_data,
                ctx.swf_version,
                fqn,
                ctx.generated,
            ) {
                out.push(stmt);
            }
        } else {
            out.extend(decl_one(ctx, trait_, fqn.as_slice()));
        }
    }
}
