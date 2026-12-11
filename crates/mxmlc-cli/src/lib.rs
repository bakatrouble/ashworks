//! `mxmlc-cli` library surface: the single-file compile pipeline split into
//! pipeline phases so the `#[cfg(test)]`-free `src/` tree stays under the
//! 400-line layout cap.
//!
//! The binary (`src/main.rs`) only collects argv and forwards stdio; all
//! pipeline logic lives here. Production entry point is [`cli::run`].

pub mod cli;
pub mod movie;
pub mod staging;
