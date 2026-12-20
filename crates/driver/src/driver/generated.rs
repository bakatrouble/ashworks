//! `CompilerAPI.addGeneratedSources` drain
//! (`CompilerAPI.java:3497-3555`): units record generated embed
//! classes during `generate` (`UnitEmbedClass` rows, the port's
//! counterpart of `CompilationUnit.generatedSources`); the driver
//! appends them as sources at Java's call sites (batch1 windows,
//! batch2 per-unit steps), registers QName/MultiName in the symbol
//! table, and records the host dependency the Java arm adds to
//! `u.expressions`. Java clears the host's generated map after
//! processing (`:3548`); the port retains `embed_classes` on the
//! host (CLI asset routing and cache payloads read it post-batch)
//! and stays idempotent via the staged-source presence check.

use std::ops::Range;

use super::unit_setup;
use crate::{CompilationUnit, CompileError, Driver, MultiName, Source, SymbolTable};

impl Driver<'_> {
    /// Append embed-class sources recorded by units in `range`
    /// that are not staged yet, then ensure their units exist.
    pub(super) fn add_generated_sources(
        &mut self,
        sources: &mut Vec<Source>,
        units: &mut Vec<CompilationUnit>,
        symbols: &mut SymbolTable,
        range: Range<usize>,
    ) -> Result<(), CompileError> {
        let hosts: Vec<String> = sources[range].iter().map(|s| s.name.clone()).collect();
        let mut appended = false;
        for host in &hosts {
            let idx = unit_setup::unit_idx(units, host);
            let embeds = units[idx].assets.embed_classes.clone();
            for embed in embeds {
                let gname = format!("{}.as", embed.qname.to_string().replace('.', "/"));
                let generated = Source::generated_with_kind(gname.clone(), embed.code, embed.kind);
                // Java stages the source unconditionally but its
                // phase functions skip sources with no compiler
                // (`getCompiler` null); port `ensure_fresh_units`
                // hard-errors instead, so skip staging here when
                // no registered compiler supports the generated
                // source (hermetic single-adapter drivers).
                if !sources.iter().any(|s| s.name == gname)
                    && self.compiler_for(&generated).is_some()
                {
                    sources.push(generated);
                    appended = true;
                    // `registerMultiName` + `registerQName` (`:3535-3538`).
                    let dotted = embed.qname.to_string();
                    symbols.register_qname(&embed.qname, &gname);
                    let (namespace, local) = match dotted.rfind('.') {
                        Some(at) => (&dotted[..at], &dotted[at + 1..]),
                        None => ("", dotted.as_str()),
                    };
                    symbols.register_multi_name(
                        &MultiName::new(
                            vec![flex_ids::Symbol::intern(namespace)],
                            flex_ids::Symbol::intern(local),
                        ),
                        &embed.qname,
                    );
                }
                units[idx].deps.add(embed.qname);
            }
        }
        if appended {
            unit_setup::ensure_fresh_units(sources, units, &self.compilers, &mut self.errors)?;
        }
        Ok(())
    }
}
