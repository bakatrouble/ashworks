//! FLEX-307 prototype equivalence tests: the table-driven
//! legacy parser vs the current derive-generated compc parser
//! (`CompcArgs::parse`) on the same argv, plus TOML/env
//! layering, the modern clap builder, and the typed view.

mod equivalence;
mod layers;
