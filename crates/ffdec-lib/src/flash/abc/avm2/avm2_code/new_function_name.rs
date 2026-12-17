// SPDX-License-Identifier: LGPL-3.0-or-later
//! NewFunction naming segment of `toSourceOutput`
//! (AVM2Code.java lines 2071-2104), split for the line
//! gate. Out-of-range pattern probes skip the segment
//! (Java would throw ArrayIndexOutOfBounds; documented
//! guard).

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::avm2_instructions;

use super::Avm2Code;
use super::to_source_output::ToSourceParams;

/// Detects the `with`-function naming pattern around
/// a NewFunction. On a match it performs the upstream
/// mutations (pop with-scope, finishBlock,
/// moveToStack, drop the with output) and returns
/// `(function_name, Some(ip_to_continue_from))` where
/// the second value is Java's `ip + plus + 4` (the
/// caller still applies its own `ip++` after
/// translate). No match returns `("", None)`.
pub(super) fn new_function_name_segment(
    code: &Avm2Code,
    params: &mut ToSourceParams<'_>,
    ip: usize,
) -> (String, Option<usize>) {
    let start = params.start;
    let end = params.end;
    if ip < start + 2 || ip > end.saturating_sub(4) {
        return (String::new(), None);
    }
    let Some(prev2) = code.code.get(ip - 2) else {
        return (String::new(), None);
    };
    if prev2.definition.code != avm2_instructions::NewObject
        || prev2.operands.first().copied().unwrap_or(0) != 0
    {
        return (String::new(), None);
    }
    let Some(prev1) = code.code.get(ip - 1) else {
        return (String::new(), None);
    };
    if prev1.definition.code != avm2_instructions::PushWith {
        return (String::new(), None);
    }
    let plus = usize::from(
        code.code
            .get(ip + 1)
            .is_some_and(|ins| ins.definition.code == avm2_instructions::Dup),
    );
    let Some(psco) = code.code.get(ip + 1 + plus) else {
        return (String::new(), None);
    };
    if psco.definition.code != avm2_instructions::GetScopeObject {
        return (String::new(), None);
    }
    let scope_len = i32::try_from(params.local_scope_stack.items().len()).unwrap_or(i32::MAX);
    if psco.operands.first().copied().unwrap_or(0) != scope_len - 1 {
        return (String::new(), None);
    }
    let Some(swap_ins) = code.code.get(ip + plus + 2) else {
        return (String::new(), None);
    };
    if swap_ins.definition.code != avm2_instructions::Swap {
        return (String::new(), None);
    }
    let Some(pop_scope_ins) = code.code.get(ip + plus + 4) else {
        return (String::new(), None);
    };
    if pop_scope_ins.definition.code != avm2_instructions::PopScope {
        return (String::new(), None);
    }
    let Some(set_prop_ins) = code.code.get(ip + plus + 3) else {
        return (String::new(), None);
    };
    if set_prop_ins.definition.code != avm2_instructions::SetProperty {
        return (String::new(), None);
    }
    let constants = Avm2ConstantPool::new(params.abc.clone());
    let function_name = constants.multiname_get_name(
        set_prop_ins.operands.first().copied().unwrap_or(0),
        &params.used_deobfuscations,
        &params.fully_qualified_names,
        true,
        true,
    );
    params.local_scope_stack.pop();
    params.stack.finish_block(params.output);
    params.stack.move_to_stack(params.output);
    params.output.pop();
    (function_name, Some(ip + plus + 4))
}
