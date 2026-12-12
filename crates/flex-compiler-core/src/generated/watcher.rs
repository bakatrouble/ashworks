//! The `_<Main>WatcherSetupUtil` class (`WatcherSetupUtil.vm` port).

use std::fmt::Write as _;
/// Inputs to [`emit_watcher_setup_util`].
#[derive(Debug, Clone)]
pub struct WatcherData {
    pub class_name: String,
    pub main_class: String,
    /// Simple property-chain specs for `setup()`: `(binding id,
    /// segments)` pairs in emission order (two-way `fx:Binding`s add a
    /// destination-root chain under their own id); segments encode as
    /// `name@ev1,ev2` (`!` = non-committing) or `[index]`. `None`
    /// emits the skeleton body.
    pub chains: Option<Vec<(usize, Vec<String>)>>,
}

/// The `_<Main>WatcherSetupUtil` class (structural port of
/// `WatcherSetupUtil.vm` output: static `init` binding the util onto the
/// document class, plus `IWatcherSetupUtil2.setup`. With
/// [`WatcherData::chains`] the setup body is the template's
/// `writePropertyWatcher`/`writeWatcherBottom` shape for plain dotted
/// property chains; without them it stays the skeleton (the full
/// per-binding watcher graph is future work owned with the
/// databinding pass).
#[must_use]
pub fn emit_watcher_setup_util(data: &WatcherData) -> String {
    let mut out = String::new();
    out.push_str("package\n{\n");
    out.push_str("import mx.core.IFlexModuleFactory;\n");
    if data.chains.is_some() {
        // `WatcherSetupUtil.vm` header imports, in template order.
        out.push_str("import mx.binding.ArrayElementWatcher;\n");
        out.push_str("import mx.binding.FunctionReturnWatcher;\n");
    }
    out.push_str("import mx.binding.IWatcherSetupUtil2;\n");
    if data.chains.is_some() {
        out.push_str("import mx.binding.PropertyWatcher;\n");
        out.push_str("import mx.binding.RepeaterComponentWatcher;\n");
        out.push_str("import mx.binding.RepeaterItemWatcher;\n");
        out.push_str("import mx.binding.StaticPropertyWatcher;\n");
        out.push_str("import mx.binding.XMLWatcher;\n");
    }
    out.push_str("import mx.binding.Watcher;\n");
    out.push_str("\n[ExcludeClass]\n");
    let _ = writeln!(out, "public class {}", data.class_name);
    out.push_str("    implements mx.binding.IWatcherSetupUtil2\n");
    out.push_str("{\n");
    let _ = writeln!(out, "    public function {}()", data.class_name);
    out.push_str("    {\n");
    out.push_str("        super();\n");
    out.push_str("    }\n\n");
    out.push_str("    public static function init(fbs:IFlexModuleFactory):void\n");
    out.push_str("    {\n");
    let _ = writeln!(out, "        import {};", data.main_class);
    let _ = write!(
        out,
        "        ({}).watcherSetupUtil = new {}();",
        data.main_class, data.class_name
    );
    out.push_str("    }\n\n");
    out.push_str("    public function setup(target:Object,\n");
    out.push_str("                          propertyGetter:Function,\n");
    out.push_str("                          staticPropertyGetter:Function,\n");
    out.push_str("                          bindings:Array,\n");
    out.push_str("                          watchers:Array):void\n");
    out.push_str("    {\n");
    if let Some(chains) = data.chains.as_deref() {
        emit_property_chains(&mut out, chains);
    } else {
        out.push_str("        import mx.binding.PropertyWatcher;\n");
        out.push_str("        if (target == null || watchers == null) {\n");
        out.push_str("            return;\n");
        out.push_str("        }\n");
        out.push_str("        var watcher:PropertyWatcher = new PropertyWatcher(\"\", null);\n");
        out.push_str("        watchers.push(watcher);\n");
        out.push_str("        if (bindings == null || propertyGetter == null) {\n");
        out.push_str("            return;\n");
        out.push_str("        }\n");
    }
    out.push_str("    }\n");
    out.push_str("}\n\n}\n");
    out
}

/// One emitted root tree: binding id, root segment, and nodes as
/// `(watcher id, parent watcher id, segment)`.
type ChainGroup = (usize, String, Vec<(usize, usize, String)>);

/// Assign watcher ids in emission order, merging chains that share
/// a binding id and root segment and whose tails are all
/// array-element segments under the first chain's root.
fn chain_groups(ordered: Vec<&(usize, Vec<String>)>) -> Vec<ChainGroup> {
    let mut groups: Vec<ChainGroup> = Vec::new();
    let mut next = 0usize;
    for (bid, chain) in ordered {
        let root_seg = chain[0].clone();
        let ae_only = chain[1..].iter().all(|s| s.starts_with('['));
        let merge_into = if ae_only {
            groups
                .iter()
                .position(|(b, r, _)| b == bid && *r == root_seg)
        } else {
            None
        };
        let (group_idx, mut parent) = if let Some(gi) = merge_into {
            (gi, groups[gi].2[0].0)
        } else {
            let rid = next;
            next += 1;
            groups.push((*bid, root_seg.clone(), vec![(rid, rid, root_seg)]));
            (groups.len() - 1, rid)
        };
        for seg in chain.iter().skip(1) {
            groups[group_idx].2.push((next, parent, seg.clone()));
            parent = next;
            next += 1;
        }
    }
    groups
}

/// `writeWatcher` + `writeWatcherBottom` for property chains:
/// one `PropertyWatcher` per name segment (its `[Bindable]` change
/// events as the events object, the binding as listener;
/// `propertyGetter` only on the parentless root), an
/// `ArrayElementWatcher` per `[index]` segment (the evaluation
/// closure returns the index expression), and an `XMLWatcher` per
/// `name@xml` segment, then per root `updateParent(target)` and
/// `addChild` down the tree (array elements first link
/// `arrayWatcher` to their parent). Roots emit in the reference
/// `HashMap` bucket order over root names (`rootWatchers`); chains
/// sharing a binding id and root whose tails are all array-element
/// segments share one root watcher.
fn emit_property_chains(out: &mut String, chains: &[(usize, Vec<String>)]) {
    let chains: Vec<&(usize, Vec<String>)> = chains
        .iter()
        .filter(|(_, chain)| !chain.is_empty())
        .collect();
    let mut root_names: Vec<&str> = Vec::new();
    for (_, chain) in &chains {
        let name = chain[0].split('@').next().unwrap_or("");
        if !root_names.contains(&name) {
            root_names.push(name);
        }
    }
    let mut cap = 16u32;
    while u32::try_from(root_names.len()).unwrap_or(u32::MAX) > cap * 3 / 4 {
        cap *= 2;
    }
    let mut ordered = chains;
    ordered.sort_by_key(|(_, chain)| {
        let name = chain[0].split('@').next().unwrap_or("");
        java_bucket_cap(name, cap)
    });
    let groups = chain_groups(ordered);
    for (bid, _, nodes) in &groups {
        for (pos, (id, _, seg)) in nodes.iter().enumerate() {
            if let Some(expr) = seg.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                let _ = writeln!(
                    out,
                    "        watchers[{id}] = new mx.binding.ArrayElementWatcher(target, function():* {{ return {}; }}, [bindings[{bid}]]);",
                    ae_expr(expr)
                );
            } else if seg.split_once('@').is_some_and(|(_, ev)| ev == "xml") {
                let name = seg.split('@').next().unwrap_or("");
                let _ = writeln!(
                    out,
                    "        watchers[{id}] = new mx.binding.XMLWatcher(\"{name}\", [bindings[{bid}]]);"
                );
            } else {
                let (name, events) = seg_events(seg);
                let getter = if pos == 0 { "propertyGetter" } else { "null" };
                let _ = writeln!(
                    out,
                    "        watchers[{id}] = new mx.binding.PropertyWatcher(\"{name}\", {events}, [bindings[{bid}]], {getter});"
                );
            }
        }
    }
    for (_, _, nodes) in &groups {
        if let Some((&(root, _, _), _)) = nodes.split_first() {
            let _ = writeln!(out, "        watchers[{root}].updateParent(target);");
        }
        for (id, parent, seg) in nodes.iter().skip(1) {
            if seg.starts_with('[') {
                let _ = writeln!(
                    out,
                    "        watchers[{id}].arrayWatcher = watchers[{parent}];"
                );
            }
            let _ = writeln!(out, "        watchers[{parent}].addChild(watchers[{id}]);");
        }
    }
}

/// Array-element index expression as the reference evaluation
/// closure writes it: bare identifiers are document-rooted, so
/// they read through the setup `target` (`target.count % 3`);
/// literals (`true`/`false`/`null`, numbers) stay bare.
fn ae_expr(expr: &str) -> String {
    let chars: Vec<char> = expr.chars().collect();
    let mut out = String::with_capacity(expr.len() + 8);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '$')
            {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            if !matches!(ident.as_str(), "true" | "false" | "null") {
                out.push_str("target.");
            }
            out.push_str(&ident);
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// One name segment decoded: bare name plus its change-events object
/// literal (`{change: true, textChanged: true}`), ordered as the
/// reference `HashSet<ChangeEvent>` iterates (Java bucket order at
/// the default capacity, insertion order within a bucket). Segments
/// without `@` keep the `propertyChange` default.
fn seg_events(seg: &str) -> (String, String) {
    let (name, rest) = seg.split_once('@').unwrap_or((seg, ""));
    let mut events: Vec<(String, bool)> = Vec::new();
    if rest.is_empty() {
        events.push(("propertyChange".to_string(), true));
    } else {
        for e in rest.split(',') {
            match e.strip_prefix('!') {
                Some(bare) => events.push((bare.to_string(), false)),
                None => events.push((e.to_string(), true)),
            }
        }
    }
    events.sort_by_key(|(name, _)| java_bucket(name));
    let obj = events
        .iter()
        .map(|(name, committing)| format!("{name}: {}", if *committing { "true" } else { "false" }))
        .collect::<Vec<_>>()
        .join(", ");
    (name.to_string(), format!("{{{obj}}}"))
}

/// Java `HashMap` bucket index (default capacity 16) for one event
/// name — the reference `HashSet<ChangeEvent>` iteration order.
fn java_bucket(name: &str) -> u32 {
    java_bucket_cap(name, 16)
}

/// Java `HashMap` bucket index at the given power-of-two capacity.
fn java_bucket_cap(name: &str, cap: u32) -> u32 {
    #[allow(
        clippy::cast_sign_loss,
        reason = "Java HashMap spreading operates on the unsigned bit pattern"
    )]
    let h = flex_media::java_string_hash(name) as u32;
    (h ^ (h >> 16)) & (cap - 1)
}
