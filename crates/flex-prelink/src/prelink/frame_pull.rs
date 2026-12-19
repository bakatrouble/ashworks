//! `[Frame]` loader/extra-class source pull for `run` (split from
//! `prelink/mod.rs` for the layout cap).

use std::collections::HashSet;

use super::DependencyPreLink;
use super::helpers;
use flex_resolve::{CompilationUnit, Source, SymbolTable};

impl DependencyPreLink {
    /// Stage `[Frame]` loader/extra classes that are provided
    /// nowhere yet, from the source path — Java's `resolveMultiName`
    /// (`CompilerAPI.java:4245-4255,:4351-4360`, via the
    /// `findDefinition` pull at `:3899-3914`). Frame classes are not
    /// dependency edges, so pull them here; classes already
    /// provided (unit census, staged sources, SWC catalog) need
    /// nothing, mirroring the mixin arm in `run`. Returns `true`
    /// when a source was staged.
    pub(super) fn pull_frame_classes(
        &mut self,
        sources: &mut Vec<Source>,
        units: &[CompilationUnit],
        symbols: &SymbolTable,
    ) -> bool {
        let census: HashSet<String> = units
            .iter()
            .flat_map(|unit| unit.defs.definitions())
            .flat_map(|def| [def.to_string(), def.colon().to_string()])
            .collect();
        let mut added = false;
        for unit in units {
            let mut frame_classes: Vec<String> = Vec::new();
            if let Some(loader) = unit.context.get("frame.loader_class") {
                frame_classes.push(loader.to_string());
            }
            frame_classes.extend(unit.defs.extra_classes().map(|q| q.to_string()));
            // Licensed handlers pull like frame classes
            // (`CompilerAPI.java:4326-4338` graph-add).
            frame_classes.extend(
                unit.assets
                    .licensed_class_reqs
                    .iter()
                    .map(|req| req.handler.to_string()),
            );
            for class in frame_classes {
                if self.injected.contains(&class)
                    || census.contains(&class)
                    || census.contains(&class.replace(':', "."))
                    || helpers::already_have(sources, symbols, &class)
                    || self
                        .swc
                        .as_ref()
                        .is_some_and(|swc| swc.lookup_def(&class).is_some())
                {
                    continue;
                }
                if let Some(resolved) = self.source_path.resolve_source(&class) {
                    self.injected.insert(class);
                    sources.push(resolved);
                    added = true;
                }
            }
        }
        added
    }
}
