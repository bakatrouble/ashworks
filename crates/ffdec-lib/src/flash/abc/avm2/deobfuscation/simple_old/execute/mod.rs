// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2DeobfuscatorSimpleOld.executeInstructions`
//! (symbolic execution folding constant branches; see
//! `super` module doc). Documented deviation: the
//! static-register substitution carries a conservative
//! reassignment guard (see `super::substitution_guard`).

mod args;
mod helpers;
mod walk;
mod walk_subst;

pub use args::ExecuteInstructionsArgs;
pub(super) use helpers::pop_instruction;

use walk::ExecuteWalk;

#[must_use]
pub fn execute_instructions(
    args: ExecuteInstructionsArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
) -> (bool, i32) {
    let mut walk = ExecuteWalk::new(args);
    walk.run()
}
