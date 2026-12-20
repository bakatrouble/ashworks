//! Shared codegen state: the `Codegen` struct plus its small helpers.
//!
//! `Codegen` owns every naming decision (members, `TagN` support-function
//! numbers, binding endpoints) so the Spark factory path (`factory.rs`)
//! and the Halo descriptor path (`descriptor.rs`) share one model, the
//! way `MxmlDocument` backs both `ClassDef.vm` and `DescriptorGenerator`.

use std::collections::{BTreeMap, BTreeSet};

use super::GenOptions;
use super::states::StateOverride;

mod state_specific;

pub(crate) use state_specific::{ContentSibling, StateSpecific, content_sibling_id, target_states};
mod ident;

mod types;

pub(crate) use types::{
    EventMethod, MemberInfo, PendingBinding, StyleBlock, SupportDef, SupportEntry, TwoWayDest,
};

#[expect(
    clippy::struct_excessive_bools,
    reason = "flags mirror MxmlDocument state (halo, version, bindings, states); grouping them would obscure the port"
)]
pub(crate) struct Codegen<'a> {
    pub(crate) opts: &'a GenOptions,
    pub(crate) imports: BTreeSet<String>,
    pub(crate) members: BTreeMap<String, MemberInfo>,
    pub(crate) super_class: Option<String>,
    pub(crate) root_class: String,
    pub(crate) interfaces: Vec<String>,
    /// Class-level metadata lines (`[Frame]`, `[SWF]`, `fx:Metadata`).
    pub(crate) metadata: Vec<genco_lang_as3::Tokens>,
    /// Root `[SWF]` attribute fragments (`backgroundColor='…'`, …),
    /// emitted as one `[SWF(...)]` line before the metadata lines.
    pub(crate) swf_parts: Vec<String>,
    /// MXML 2006 (`mx:`-root) documents seed different imports.
    pub(crate) is_2006: bool,
    /// Document language namespace URI (`MxmlScanner.languageNamespace`):
    /// qualified-attribute resolution compares against it
    /// (`ComponentBuilder.qualifiedAttribute`, ComponentBuilder.java:
    /// 289-315). Empty when the document declares none.
    pub(crate) language_ns: String,
    /// FXG 2008 documents (`AbstractBuilder.java:102-107` ignore
    /// flags in `TextValueParser.parseValue`).
    pub(crate) is_fxg: bool,
    /// Halo (`mx:` root classes) take the descriptor path; Spark roots
    /// take the factory path.
    pub(crate) halo: bool,
    /// Collected verbatim (class level).
    pub(crate) scripts: Vec<String>,
    /// Constructor body lines (`// properties`: named props, content,
    /// sorted declaration calls).
    /// State lines (`currentState`, factories, `states` array) go to
    /// `states_lines` instead (emitted after the `// events` section,
    /// like `getStatesDeclaration`).
    pub(crate) body: Vec<genco_lang_as3::Tokens>,
    /// Constructor `// events` lines for root event listeners.
    pub(crate) root_events: Vec<genco_lang_as3::Tokens>,
    /// `getStatesDeclaration` lines (after `// events`, before the
    /// binding-execution loop).
    pub(crate) states_lines: Vec<genco_lang_as3::Tokens>,
    /// Root style initializers for the `moduleFactory` styleDeclaration
    /// guard (`emitComponentStyleSettings`).
    pub(crate) root_style_inits: Vec<genco_lang_as3::Tokens>,
    /// `TagN` counters by short type name (arrays, components, root).
    pub(crate) counters: BTreeMap<String, usize>,
    /// Supporting definitions + event methods in emission order.
    pub(crate) support: Vec<SupportEntry>,
    /// Declaration constructor calls, sorted by id at assembly.
    pub(crate) decl_calls: BTreeMap<String, genco_lang_as3::Tokens>,
    /// Declaration support entries, keyed by id (sorted at assembly).
    pub(crate) decl_defs: BTreeMap<String, Vec<SupportEntry>>,
    /// Halo `_documentDescriptor_` lines (built during the walk).
    pub(crate) descriptor_lines: Vec<genco_lang_as3::Tokens>,
    /// Root-attribute event methods, flushed into the support stream at
    /// the traversal position (`MovieClip` order: after named/default
    /// properties, before visual children for Halo; after content for
    /// Spark).
    pub(crate) pending_methods: Vec<EventMethod>,
    /// The root's `TagN` (consumed first, for `___Class_TagN_event`).
    pub(crate) root_tag_n: usize,
    pub(crate) root_short: String,
    /// Data bindings in document order (attribute spans + `fx:Binding`).
    pub(crate) bindings: Vec<PendingBinding>,
    /// Ids declared by `fx:XML`/`fx:XMLList` elements (their binding
    /// chains take `XMLWatcher` segments, outside the simple
    /// property-chain watcher slice).
    pub(crate) xml_roots: BTreeSet<String>,
    /// Whether any `fx:Binding` element exists (gates `_bindingExprs`).
    pub(crate) has_binding_tags: bool,
    /// `<s:states>` names in document order.
    pub(crate) state_names: Vec<String>,
    /// Rendered "other" State property initializers by state name
    /// (`basedOn`, …), from the pre-scan
    /// (`StatesModel.State.generateDefinitionBody`,
    /// StatesModel.java:1194-1211).
    pub(crate) state_props:
        std::collections::BTreeMap<String, Vec<(String, genco_lang_as3::Tokens)>>,
    /// State-group name -> member state names, in first-appearance
    /// order (`DocumentInfo.addStateGroup`, DocumentInfo.java:310-322;
    /// expanded by `StatesModel.expandState`, StatesModel.java:591-606);
    /// group names also satisfy `StatesModel.validateState`
    /// (StatesModel.java:120-126) for scoped attributes.
    pub(crate) state_groups: Vec<(String, Vec<String>)>,
    /// State-filtered visual children, in document order.
    pub(crate) state_specifics: Vec<StateSpecific>,
    /// Deferred `fx:Reparent` queue + id'd creator functions (`StatesModel` reparentNodes).
    pub(crate) reparents: super::reparent::ReparentState,
    /// DesignLayer models, creator defs, and init lines (registration order).
    pub(crate) layers: super::layers::LayerState,
    /// State-specific property/style/event overrides, in document order.
    pub(crate) state_overrides: Vec<StateOverride>,
    /// Present when `<states>` used MXML 2006 explicit overrides; holds
    /// the `_Class_StateN_c()` calls in declaration order.
    pub(crate) explicit_states: Option<Vec<String>>,
    /// `fx:Style` blocks in document order.
    pub(crate) styles: Vec<StyleBlock>,
    /// `@font-face` embed carriers from `fx:Style` blocks (url sources).
    pub(crate) font_embeds: Vec<super::values::FontEmbed>,
    /// MXML `@Embed(...)` attribute carriers (`AtEmbed` vars on the
    /// document class, emitted before the binding management vars).
    pub(crate) attr_embeds: Vec<super::attr_embed::AttrEmbed>,
    /// Element prefix → namespace URI, first wins (for `s|Type` CSS).
    pub(crate) prefix_ns: Vec<(String, String)>,
    /// Whether any `<s:states>` property element exists anywhere: only
    /// then do `includeIn`/`excludeFrom` take the factory path (a filter
    /// without a states block keeps the old deferral comment).
    pub(crate) states_declared: bool,
    /// Whether the root already carries a `currentState` property
    /// (attribute or property element): `StatesModel.setInitialState`
    /// (StatesModel.java:139-150) defaults it to the first state only
    /// when absent.
    pub(crate) root_has_current_state: bool,
    /// Accumulated attribute/initializer validation diagnostics, drained
    /// by [`generate`](super::generate) into `GenError::Validation`.
    pub(crate) validation_errors: Vec<super::model::ValidationError>,
    /// Companion classes generated for `itemRenderer` values.
    pub(crate) renderer_units: Vec<super::renderers::GeneratedUnit>,
    /// Bare class names written for class-ref-typed values (see `Generated`).
    pub(crate) class_refs: Vec<String>,
    /// Enclosing repeater source ids, outermost first
    /// (`Model.getRepeaterParents`, `Model.java:289-305`).
    pub(crate) repeater_stack: Vec<String>,
    /// Repeater parents recorded per declared member: the stack at
    /// declaration time, first declaration wins. Binding emission
    /// reads a destination member's list for `RepeatableBinding`
    /// (`BindingExpression.isRepeatable`,
    /// `BindingExpression.java:761-763`).
    pub(crate) member_rep_parents: BTreeMap<String, Vec<String>>,
    /// Repeater parents of the binding currently being walked for
    /// watcher chains (the legacy, non-simulated walk): Java's
    /// evaluator holds `currentBindingExpression` for the whole
    /// source walk (`DataBindingFirstPassEvaluator.java:1245-1296`
    /// consults its destination), so the legacy walk stashes the
    /// same context here. The simulated walk carries it on `Sim`.
    pub(crate) watch_dest_parents: std::cell::RefCell<Vec<String>>,
}

impl<'a> Codegen<'a> {
    pub(crate) fn new(opts: &'a GenOptions) -> Self {
        Codegen {
            opts,
            imports: BTreeSet::new(),
            members: BTreeMap::new(),
            super_class: None,
            root_class: String::new(),
            interfaces: Vec::new(),
            metadata: Vec::new(),
            swf_parts: Vec::new(),
            is_2006: false,
            language_ns: super::names::MXML_2009.to_string(),
            is_fxg: false,
            halo: false,
            scripts: Vec::new(),
            body: Vec::new(),
            root_events: Vec::new(),
            states_lines: Vec::new(),
            root_style_inits: Vec::new(),
            counters: BTreeMap::new(),
            support: Vec::new(),
            decl_calls: BTreeMap::new(),
            decl_defs: BTreeMap::new(),
            descriptor_lines: Vec::new(),
            pending_methods: Vec::new(),
            root_tag_n: 0,
            root_short: String::new(),
            bindings: Vec::new(),
            xml_roots: BTreeSet::new(),
            has_binding_tags: false,
            state_names: Vec::new(),
            state_props: std::collections::BTreeMap::new(),
            state_groups: Vec::new(),
            state_specifics: Vec::new(),
            reparents: super::reparent::ReparentState::default(),
            layers: super::layers::LayerState::default(),
            state_overrides: Vec::new(),
            explicit_states: None,
            styles: Vec::new(),
            font_embeds: Vec::new(),
            attr_embeds: Vec::new(),
            prefix_ns: vec![(
                "xml".to_string(),
                "http://www.w3.org/XML/1998/namespace".to_string(),
            )],
            states_declared: false,
            root_has_current_state: false,
            validation_errors: Vec::new(),
            renderer_units: Vec::new(),
            class_refs: Vec::new(),
            repeater_stack: Vec::new(),
            member_rep_parents: BTreeMap::new(),
            watch_dest_parents: std::cell::RefCell::new(Vec::new()),
        }
    }
    /// Next `TagN` number for a short type name (`Array`, `Button`, …).
    /// Counts every node, including ones that never get a function
    /// (inline arrays still consume numbers, like the reference).
    pub(crate) fn next_num(&mut self, short: &str) -> usize {
        let slot = self.counters.entry(short.to_string()).or_insert(0);
        *slot += 1;
        *slot
    }
    pub(crate) fn import(&mut self, class: &str) {
        if class.contains('.') {
            self.imports.insert(class.to_string());
        }
    }

    /// Record the superclass import verbatim, dotless included
    /// (Java `addImportName`, `DocumentInfo.java:159-165`): a
    /// same-package sibling emits `import Base;`. Other dotless
    /// type names stay out (the goldens' shape).
    pub(crate) fn import_superclass(&mut self, class: &str) {
        if !class.is_empty() {
            self.imports.insert(class.to_string());
        }
    }

    /// Register an MXML `@Embed(...)` attribute value as a document
    /// embed carrier (`AbstractBuilder.embed` → `AtEmbed.create`):
    /// returns the carrier identifier to assign, or `None` when the
    /// value is not an embed directive.
    pub(crate) fn attr_embed_expr(&mut self, value: &str, ty: Option<&str>) -> Option<String> {
        let trimmed = value.trim();
        if !trimmed.starts_with("@Embed(") {
            return None;
        }
        let str_type = ty == Some("String");
        let embed =
            super::attr_embed::parse_at_embed(trimmed, self.opts.embed_base.as_deref(), str_type)?;
        let prop = embed.prop.clone();
        if !self.attr_embeds.iter().any(|e| e.prop == prop) {
            self.attr_embeds.push(embed);
        }
        Some(prop)
    }

    /// Declare a member (sorted by name at assembly like
    /// `MxmlDocument.declarations`). Explicit ids go through the
    /// reference `registerVariable` checks (`InterfaceCompiler`):
    /// valid identifier, then duplicate, then class-name match.
    /// Autogenerated endpoints skip validation (first wins, like before).
    pub(crate) fn declare(
        &mut self,
        name: &str,
        ty: &str,
        auto: bool,
        inspectable: bool,
        line: u32,
    ) -> Result<(), super::GenError> {
        if !auto {
            if !is_valid_identifier(name) {
                return Err(super::GenError::InvalidIdentifier {
                    id: name.to_string(),
                    line,
                });
            }
            if self.members.contains_key(name) {
                return Err(super::GenError::IdentifierUsedMoreThanOnce {
                    id: name.to_string(),
                    line,
                });
            }
            if name == self.opts.class_name {
                return Err(super::GenError::IdentifierMatchesClassName {
                    name: name.to_string(),
                    line,
                });
            }
        }
        self.members.entry(name.to_string()).or_insert(MemberInfo {
            ty: ty.to_string(),
            auto,
            inspectable,
            bindable: false,
            repeater_array: !self.repeater_stack.is_empty(),
            line,
        });
        // First declaration fixes the member's repeater parents
        // (`Model.getRepeaterParents` over the model chain).
        self.member_rep_parents
            .entry(name.to_string())
            .or_insert_with(|| self.repeater_stack.clone());
        Ok(())
    }
    /// `@font-face` declarations for the loader `info()` fonts entry.
    pub(crate) fn collected_fonts(&self) -> Vec<super::FontFaceInfo> {
        self.font_embeds
            .iter()
            .map(|f| super::FontFaceInfo {
                family: f.family.clone(),
                bold: f.bold,
                italic: f.italic,
            })
            .collect()
    }
    pub(crate) fn stmt(&mut self, line: genco_lang_as3::Tokens) {
        self.body.push(line);
    }

    pub(crate) fn comment(&mut self, text: &str) {
        let mut line = genco_lang_as3::Tokens::new();
        line.append("// ");
        line.append(text);
        self.stmt(line);
    }
}

pub use ident::{is_valid_identifier, is_valid_state_identifier};
