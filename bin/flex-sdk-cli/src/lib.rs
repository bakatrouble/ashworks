//! `flex-sdk-cli`: the Apache Flex SDK `bin/` command-line tools
//! in one crate (FLEX-238).
//!
//! Each tool that used to be its own `bin/<tool>-cli` crate now
//! lives here as one module (`asc`, `asdoc`, `asformat`, `compc`,
//! `copylocale`, `digest`, `fdb`, `fontswf`, `mxmlc`,
//! `swcdepends`), preserving its public `run` entry point, argv
//! semantics and exit codes. The historical binary names are
//! preserved as thin `[[bin]]` mains delegating to
//! [`dispatch::run_named`] by tool name, so
//! `target/release/<tool>` keeps working for scripts and the
//! golden harness. The modern `flex` front end is its own
//! crate, `flex-cli` (`bin/flex-cli`), which delegates here.
//!
//! Deliberately NOT merged (see the FLEX-238 census comment):
//! `ffdec-cli` (LGPL-3.0-or-later; linking `ffdec-lib` here would
//! pull it into every consumer of this crate, including the
//! `flex-compiler` facade), `swf-inspect` (dev tool, consumed as
//! a library by `golden-harness`/`abc-*`), `abc-transplant`,
//! `abc-verify` and `flex-lsp` — all remain separate crates.

pub mod asc;
pub mod asdoc;
pub mod asformat;
pub mod compc;
pub mod copylocale;
pub mod digest;
pub mod dispatch;
pub mod fdb;
pub mod fontswf;
pub mod mxmlc;
pub mod swcdepends;
