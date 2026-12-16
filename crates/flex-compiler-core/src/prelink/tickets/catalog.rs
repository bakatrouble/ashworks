//! Immutable catalog half of the ticket graph (slice 33).
//!
//! Built once per compile in [`Catalog::load`] (the caller caches
//! it by SWC locations), then shared as cheap `Arc`-backed node
//! templates across every `build_graph` rebuild. Resolved edges
//! and node indices stay per-build: app defs shadow catalog defs
//! and watcher/unit sets vary by snapshot.

use std::collections::{HashMap, HashSet};

use super::super::wave_graph::{ScriptInfo, catalog_scripts};
use super::sim::{Dep, NodeKind, TicketNode};
use super::wiring::wire_node_deps;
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
    /// Dotted raw dep name -> template node indices using it, so a
    /// build with app defs shadowing a name can rewire just those
    /// nodes instead of rescanning all 26k catalog edges.
    pub dep_users: HashMap<String, Vec<usize>>,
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
        let mut swc_templates = templates(swc_scripts, "swc", NodeKind::Swc, false);
        let mut player_templates = templates(player_scripts, "player", NodeKind::Player, true);
        // Wire the immutable catalog half once against a resolver
        // built only from catalog/player defs. `build_graph` clones
        // these pre-wired nodes and rewires only nodes whose raw
        // dep names are shadowed by that build's app definitions.
        let swc_len = swc_templates.len();
        let mut resolver: HashMap<String, Dep> = HashMap::new();
        for (index, node) in swc_templates.iter().enumerate() {
            for def in node.defs.iter() {
                resolver.entry(def.clone()).or_insert(Dep::Node(index));
            }
        }
        for (index, node) in player_templates.iter().enumerate() {
            for def in node.defs.iter() {
                resolver
                    .entry(def.clone())
                    .or_insert(Dep::Node(swc_len + index));
            }
        }
        let mut dep_users: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, node) in swc_templates
            .iter()
            .chain(player_templates.iter())
            .enumerate()
        {
            for (name, _) in node.raw_deps.iter() {
                dep_users.entry(name.clone()).or_default().push(index);
            }
        }
        let no_watchers: HashSet<&str> = HashSet::new();
        let mut cache: HashMap<String, Dep> = HashMap::new();
        for node in swc_templates.iter_mut().chain(player_templates.iter_mut()) {
            wire_node_deps(
                node,
                &resolver,
                &no_watchers,
                &player_defs,
                &HashSet::new(),
                &mut cache,
            );
        }
        Self {
            swc_templates,
            player_templates,
            player_defs,
            components,
            dep_users,
        }
    }
}
