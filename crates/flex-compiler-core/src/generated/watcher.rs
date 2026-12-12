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

/// `writeWatcher` + `writeWatcherBottom` for plain property chains:
/// one `PropertyWatcher` per name segment (its `[Bindable]` change
/// events as the events object, the binding as listener;
/// `propertyGetter` only on the parentless root) and an
/// `ArrayElementWatcher` per `[index]` segment (the evaluation
/// closure returns the index expression), then per chain
/// `updateParent(target)` on the root and `addChild` down the chain
/// (array elements first link `arrayWatcher` to their parent).
fn emit_property_chains(out: &mut String, chains: &[(usize, Vec<String>)]) {
    let mut next = 0usize;
    let mut roots: Vec<Vec<usize>> = Vec::with_capacity(chains.len());
    for (bid, chain) in chains {
        let mut ids = Vec::with_capacity(chain.len());
        for (j, seg) in chain.iter().enumerate() {
            if let Some(expr) = seg.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                let _ = writeln!(
                    out,
                    "        watchers[{next}] = new mx.binding.ArrayElementWatcher(target, function():* {{ return {expr}; }}, [bindings[{bid}]]);"
                );
            } else {
                let (name, events) = seg_events(seg);
                let getter = if j == 0 { "propertyGetter" } else { "null" };
                let _ = writeln!(
                    out,
                    "        watchers[{next}] = new mx.binding.PropertyWatcher(\"{name}\", {events}, [bindings[{bid}]], {getter});"
                );
            }
            ids.push(next);
            next += 1;
        }
        roots.push(ids);
    }
    for (ids, (_, chain)) in roots.iter().zip(chains) {
        if let Some((&root, _)) = ids.split_first() {
            let _ = writeln!(out, "        watchers[{root}].updateParent(target);");
        }
        for i in 1..ids.len() {
            if chain[i].starts_with('[') {
                let _ = writeln!(
                    out,
                    "        watchers[{}].arrayWatcher = watchers[{}];",
                    ids[i],
                    ids[i - 1]
                );
            }
            let _ = writeln!(
                out,
                "        watchers[{}].addChild(watchers[{}]);",
                ids[i - 1],
                ids[i]
            );
        }
    }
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
    #[allow(
        clippy::cast_sign_loss,
        reason = "Java HashMap spreading operates on the unsigned bit pattern"
    )]
    let h = flex_media::java_string_hash(name) as u32;
    (h ^ (h >> 16)) & 15
}
