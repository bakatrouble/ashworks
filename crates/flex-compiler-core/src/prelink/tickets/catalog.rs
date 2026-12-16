//! Immutable catalog half of the ticket graph (slice 33).
//!
//! Built once per compile in [`Catalog::load`] (the caller caches
//! it by SWC locations), then shared as cheap `Arc`-backed node
//! templates across every `build_graph` rebuild. Resolved edges
//! and node indices stay per-build: app defs shadow catalog defs
//! and watcher/unit sets vary by snapshot.

use std::collections::HashSet;

use super::super::wave_graph::{ScriptInfo, catalog_scripts};
use super::sim::{NodeKind, TicketNode};
use crate::GeneratedKind;

/// One catalog script as `(defs, (dep id, kind code) edges)`.
pub type ScriptData = (Vec<String>, Vec<(String, String)>);

/// Catalog half of the graph, loaded once and cached by the caller.
/// Slice 33: the immutable SWC/player script nodes are built here
/// once and reused as cheap `Arc`-sharing clones by every
/// `build_graph` rebuild (the 32 distinct ticket snapshots); their
/// defs/raw deps never depend on units, factor, or phase. Resolved
/// edges and node indices are still computed per build — app defs
/// shadow catalog defs and watcher/unit sets vary by snapshot.
#[derive(Debug)]
pub struct Catalog {
    pub swc_templates: Vec<TicketNode>,
    pub player_templates: Vec<TicketNode>,
    pub player_defs: HashSet<String>,
    pub components: HashSet<String>,
}

impl Catalog {
    pub(super) fn load(swc: &crate::resolve::SwcLibpath) -> Self {
        let (scripts, player_defs, player_scripts, components) = catalog_scripts(swc);
        let convert = |scripts: Vec<ScriptInfo>| {
            scripts
                .into_iter()
                .map(|script| {
                    let deps = script
                        .deps
                        .into_iter()
                        .map(|(id, dep_type)| {
                            let kind = dep_type
                                .as_deref()
                                .and_then(|t| t.chars().next())
                                .map_or_else(String::new, |c| c.to_string());
                            (id, kind)
                        })
                        .collect();
                    (script.defs, deps)
                })
                .collect()
        };
        Self::from_scripts(
            convert(scripts),
            convert(player_scripts),
            player_defs,
            components,
        )
    }

    /// Construct a catalog from script data. Public so tests can
    /// build the same immutable templates `Catalog::load` caches.
    #[must_use]
    pub fn from_scripts(
        swc_scripts: Vec<ScriptData>,
        player_scripts: Vec<ScriptData>,
        player_defs: HashSet<String>,
        components: HashSet<String>,
    ) -> Self {
        let templates = |data: Vec<ScriptData>, prefix: &str, kind: NodeKind, internal: bool| {
            data.into_iter()
                .map(|(defs, deps)| {
                    let name = format!("{prefix}:{}", defs.first().map_or("?", String::as_str));
                    TicketNode::new(name, kind, GeneratedKind::None, defs, deps, internal, 0)
                })
                .collect::<Vec<_>>()
        };
        Self {
            swc_templates: templates(swc_scripts, "swc", NodeKind::Swc, false),
            player_templates: templates(player_scripts, "player", NodeKind::Player, true),
            player_defs,
            components,
        }
    }
}
