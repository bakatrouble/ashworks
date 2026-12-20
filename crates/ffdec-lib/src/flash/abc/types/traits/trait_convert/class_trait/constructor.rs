// SPDX-License-Identifier: LGPL-3.0-or-later
//! Constructor printing split from `class_body` (layout limit).

use genco::{quote, quote_in};
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::graph::dotted_chain::DottedChain;

use super::plain_name;

/// Constructor printing (Java instance
/// initializer block of `TraitClass.toString`).
#[expect(
    clippy::too_many_arguments,
    reason = "Java block arity mirrors the upstream signature"
)]
pub(super) fn write_constructor(
    out: &mut genco_lang_as3::Tokens,
    abc: &Rc<Abc>,
    pool: &Avm2ConstantPool,
    instance: &ash_abc_core::structured::Instance,
    iinit: Option<&(usize, Rc<ash_abc_core::structured::MethodBody>)>,
    iinit_items: Option<&crate::ir::Body>,
    iinit_names: Option<&std::collections::HashMap<i32, String>>,
    swf_version: i32,
    script_index: i32,
    class_index: i32,
    fully_qualified_names: &[DottedChain],
    first: &mut bool,
    heuristic_local_names: bool,
    deobfuscation_mode: i32,
) {
    if !*first {
        // Line terminator in the sequential writer (no parent template rows).
        quote_in!(*out => $['\r']);
    }
    *first = false;
    let ctor_name = plain_name(
        pool,
        &Trait {
            name: instance.name,
            kind: 0,
            slot_or_disp: 0,
            type_or_target: 0,
            value: 0,
            value_kind: 0,
            metadata: None,
        },
        true,
    );
    let params_toks: Option<genco_lang_as3::Tokens> = abc
        .methods
        .get(usize::try_from(instance.init_method).unwrap_or(usize::MAX))
        .map(|method| {
            let body_ref = iinit.map(|(_, body)| body.as_ref());
            crate::flash::abc::avm2::avm2_code::method_asm::param_str_tokens(
                pool,
                abc,
                method,
                body_ref,
                fully_qualified_names,
            )
            .into_as3()
        });
    let mut body_toks = genco_lang_as3::Tokens::new();
    if let (Some((_, body_rc)), Some(items)) = (iinit, iinit_items) {
        crate::flash::abc::types::method_body::write_method_body_items_full_with_names(
            &mut body_toks,
            abc,
            body_rc,
            items,
            swf_version,
            script_index,
            class_index,
            vec![body_rc.clone()],
            fully_qualified_names,
            &HashSet::new(),
            &HashSet::new(),
            heuristic_local_names,
            deobfuscation_mode,
            iinit_names.cloned().unwrap_or_default(),
        );
    }
    let whole: genco_lang_as3::Tokens = quote! {
        public function $ctor_name($params_toks) {
            $(ref toks { toks.indent(); })
            $body_toks
            $(ref toks { toks.unindent(); })
        }
    };
    quote_in!(*out => $whole);
}
