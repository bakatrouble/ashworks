//! Companion MXML renderer units queued by the PreLink batch.

use super::batch::GeneratedBatch;
use super::harvest::push_watcher_unit;
use flex_resolve::{CompilationUnit, GeneratedKind};

pub(super) fn push(units: &[CompilationUnit], batch: &mut GeneratedBatch) {
    // Companion classes emitted by the MXML generator for
    // `itemRenderer` values (inline fx:Component and named source
    // classes), plus their watcher-setup units.
    for unit in units {
        let Some(names) = unit.context.get("mxml.extra_units") else {
            continue;
        };
        for name in names.split(',') {
            if let Some(code) = unit.context.get(&format!("mxml.extra_unit.{name}")) {
                batch.push((
                    format!("{name}-generated.as"),
                    code.to_string(),
                    true,
                    GeneratedKind::OtherGenerated,
                ));
            }
            if let Some(encoded) = unit.context.get(&format!("mxml.extra_watcher.{name}")) {
                let chains: Vec<(usize, Vec<String>)> = encoded
                    .split(';')
                    .filter_map(|entry| {
                        let (index, path) = entry.split_once(':')?;
                        Some((
                            index.parse().ok()?,
                            path.split('.').map(str::to_string).collect(),
                        ))
                    })
                    .collect();
                push_watcher_unit("", name, Some(&chains), batch);
            }
        }
    }
}
