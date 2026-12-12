//! Data bindings: setup prologue plus `emitBindingsSetup`.
//!
//! Two shapes (`ClassDefLib.vm`): the 5-argument
//! `new Binding(this, null, null, "dest", "source")` for bare document
//! sources, and the function form (source- and destination-type-directed
//! like `getDestinationTypeName`) otherwise. Watcher trees live in the
//! companion `_WatcherSetupUtil` file the reference also emits; the main
//! file only wires `_watcherSetupUtil` (that companion is not emitted
//! yet — tracked in `spike-mxml-gen.md`).

use super::names::binding_dest_type;
use super::{Codegen, Emitter};

/// Change events (and result type) resolved for one chain segment.
type SegEvents = (Vec<(String, bool)>, Option<String>);

impl Codegen<'_> {
    /// `emitBindingInitializers` (`ClassDefLib.vm`): constructor prologue
    /// wiring the `Binding` array through the generated watcher setup
    /// utility. The `getDefinitionByName` string uses the reference
    /// companion name (`_ClassWatcherSetupUtil`, as `ClassDef.vm` emits
    /// and `mxmlc -keep` materializes).
    pub(crate) fn emit_binding_initializers(&mut self, e: &mut Emitter) {
        let setup_fn = format!("_{}_bindingsSetup", self.opts.class_name);
        e.push_line(&format!("        var bindings:Array = {setup_fn}();"));
        e.push_line("        var watchers:Array = [];");
        e.push_blank();
        e.push_line("        var target:Object = this;");
        e.push_blank();
        e.push_line("        if (_watcherSetupUtil == null)");
        e.push_line("        {");
        e.push_line(&format!(
            "            var watcherSetupUtilClass:Object = getDefinitionByName(\"_{}WatcherSetupUtil\");",
            self.opts.class_name
        ));
        e.push_line("            watcherSetupUtilClass[\"init\"](null);");
        e.push_line("        }");
        e.push_blank();
        e.push_line("        _watcherSetupUtil.setup(this,");
        e.push_line(
            "                    function(propertyName:String):* { return target[propertyName]; },",
        );
        e.push_line(&format!(
            "                    function(propertyName:String):* {{ return {}[propertyName]; }},",
            self.opts.class_name
        ));
        e.push_line("                    bindings,");
        e.push_line("                    watchers);");
        e.push_blank();
        e.push_line("        mx_internal::_bindings = mx_internal::_bindings.concat(bindings);");
        e.push_line("        mx_internal::_watchers = mx_internal::_watchers.concat(watchers);");
        e.push_blank();
        e.push_blank();
    }

    /// `_<Class>_bindingsSetup` (`emitBindingsSetup`): one
    /// `mx.binding.Binding` per collected binding. Bare document sources
    /// take the 5-argument form; everything else takes the function form
    /// with the destination-type-directed source (the destination setter
    /// is `null` throughout the corpus — an explicit setter only
    /// appears for style/`ObjectProxy`/non-public destinations, which
    /// need the builder type table to detect).
    pub(crate) fn emit_bindings_setup(&mut self, e: &mut Emitter) {
        let class_name = self.opts.class_name.clone();
        e.push_line(&format!(
            "    private function _{class_name}_bindingsSetup():Array"
        ));
        e.push_line("    {");
        e.push_line("        var result:Array = [];");
        e.push_blank();
        for (i, b) in self.bindings.clone().iter().enumerate() {
            let dest_prop = b.dest.rsplit('.').next().unwrap_or(&b.dest).to_string();
            let dest_ty = binding_dest_type(&dest_prop);
            e.push_line(&format!(
                "        result[{i}] = new mx.binding.Binding(this,"
            ));
            if !b.explicit_setter && Self::binding_is_simple(&b.source) {
                e.push_line("            null,");
                e.push_line("            null,");
                e.push_line(&format!("            \"{}\"", b.dest));
                e.push_line(&format!("            , \"{}\");", b.source));
            } else {
                if dest_ty == "String" {
                    e.push_line(&format!("            function():{dest_ty}"));
                    e.push_line("            {");
                    e.push_line(&format!("                var result:* = ({});", b.source));
                    e.push_line(
                        "                return (result == undefined ? null : String(result));",
                    );
                } else {
                    e.push_line(&format!("            function():{dest_ty}"));
                    e.push_line("            {");
                    e.push_blank();
                    e.push_line(&format!("                return ({});", b.source));
                }
                e.push_line("            },");
                e.push_line("            null,");
                e.push_line(&format!("            \"{}\"", b.dest));
                e.push_line("            );");
            }
            e.push_blank();
        }
        e.push_blank();
        e.push_line("        return result;");
        e.push_line("    }");
    }
}

impl Codegen<'_> {
    /// Watcher specs for the companion `_WatcherSetupUtil` unit when
    /// every binding source is a plain dotted property path
    /// (`WatcherSetupUtil.vm` `writePropertyWatcher` shape), optionally
    /// with one trailing `[index]` segment (`writeArrayElementWatcher`;
    /// dot/bracket/paren-free index expressions only, matching the
    /// context encoding). The root segment always watches the document
    /// `[Bindable]` `propertyChange`; deeper segments resolve their
    /// change events through the component model (`Object`-typed stub
    /// roots — Model/Object declarations — stay `propertyChange`).
    /// XML roots and attribute two-way bindings stay out; bare script
    /// roots need a `[Bindable]` var. `fx:Binding` two-way bindings add
    /// a root-only destination chain. Anything else returns `None` and
    /// keeps the skeleton util. Segments encode as `name@ev1,ev2`
    /// (`!` prefix = non-committing); chains carry their binding id.
    pub(crate) fn simple_watcher_chains(&self) -> Option<Vec<(usize, Vec<String>)>> {
        if self.bindings.is_empty() {
            return None;
        }
        let mut chains: Vec<(usize, Vec<String>)> = Vec::with_capacity(self.bindings.len());
        // Binding-array ids: a two-way `fx:Binding` also emits a reverse
        // entry (its destination-root watcher references that entry).
        let mut bid = 0usize;
        for b in &self.bindings {
            if b.two_way == super::TwoWayDest::AttrPath {
                return None;
            }
            chains.push((bid, self.source_chain_segs(&b.source)?));
            bid += 1;
            if b.two_way == super::TwoWayDest::FxRootOnly {
                let root = b.dest.split('.').next()?;
                if !self.members.contains_key(root) && !self.script_has_bindable_var(root) {
                    return None;
                }
                chains.push((bid, vec![format!("{root}@propertyChange")]));
                bid += 1;
            }
        }
        Some(chains)
    }

    /// Encoded watcher segments for one binding source (see
    /// [`Self::simple_watcher_chains`]), or `None` when the source is
    /// outside the covered slice.
    fn source_chain_segs(&self, source: &str) -> Option<Vec<String>> {
        let (path, index) = match source.rsplit_once('[') {
            Some((path, rest)) => {
                let expr = rest.strip_suffix(']')?;
                let expr = expr.trim();
                if expr.is_empty()
                    || expr.bytes().any(|c| {
                        !(c.is_ascii_alphanumeric()
                            || matches!(c, b'_' | b'$' | b' ' | b'%' | b'+' | b'-' | b'*' | b'/'))
                    })
                {
                    return None;
                }
                (path, Some(expr.to_string()))
            }
            None => (source, None),
        };
        let segs: Vec<String> = path.split('.').map(str::to_string).collect();
        if segs.iter().any(|s| !super::scope::is_valid_identifier(s)) {
            return None;
        }
        let root = &segs[0];
        if self.xml_roots.contains(root) {
            return None;
        }
        let mut encoded: Vec<String> = Vec::with_capacity(segs.len());
        let mut cur_ty: Option<String> = None;
        for (i, seg) in segs.iter().enumerate() {
            if i == 0 {
                match self.members.get(seg) {
                    Some(m) => {
                        cur_ty = Some(m.ty.clone());
                    }
                    None => {
                        if segs.len() > 1 || !self.script_has_bindable_var(seg) {
                            return None;
                        }
                    }
                }
                encoded.push(format!("{seg}@propertyChange"));
                continue;
            }
            let ty = cur_ty.as_deref()?;
            let (events, next_ty) = self.seg_events(ty, seg)?;
            let ev = events
                .iter()
                .map(|(name, committing)| {
                    if *committing {
                        name.clone()
                    } else {
                        format!("!{name}")
                    }
                })
                .collect::<Vec<_>>()
                .join(",");
            encoded.push(format!("{seg}@{ev}"));
            cur_ty = next_ty;
        }
        if let Some(expr) = index {
            encoded.push(format!("[{expr}]"));
        }
        Some(encoded)
    }

    /// Change events (and result type) for one deeper segment on a
    /// `ty`-typed receiver, via the component model.
    fn seg_events(&self, ty: &str, seg: &str) -> Option<SegEvents> {
        if ty == "Object" {
            return Some((
                vec![("propertyChange".to_string(), true)],
                Some("Object".to_string()),
            ));
        }
        let model = self.opts.component_model.as_ref()?;
        let prop = model.component_info(ty)?.properties.get(seg)?.clone();
        if prop.bindable_events.is_empty() {
            return None;
        }
        Some((prop.bindable_events, prop.type_name))
    }

    /// Whether a `<fx:Script>` body declares `[Bindable] var <name>`.
    fn script_has_bindable_var(&self, name: &str) -> bool {
        self.scripts.iter().any(|script| {
            script.split(';').any(|stmt| {
                stmt.contains("[Bindable")
                    && stmt
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .windows(2)
                        .any(|w| w[0] == "var" && w[1].split(':').next() == Some(name))
            })
        })
    }

    /// `<Class>_bindingExprs`: direct destination assignments, mirroring
    /// the reference's initial-execution function. Only emitted when
    /// `fx:Binding` tags exist (`hasBindingTags`); the reference skips
    /// it for attribute-only bindings.
    pub(crate) fn emit_binding_exprs(&mut self, e: &mut Emitter) {
        let class_name = self.opts.class_name.clone();
        e.push_blank();
        e.push_line(&format!(
            "    private function {class_name}_bindingExprs():void"
        ));
        e.push_line("    {");
        for b in &self.bindings {
            e.push_line(&format!("        {} = {};", b.dest, b.source));
        }
        e.push_line("    }");
    }
}
