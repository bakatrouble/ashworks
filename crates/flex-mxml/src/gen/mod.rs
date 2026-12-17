//! DOM → AS3 emitters (hand-rolled, no template engine).
//!
//! Ports the `ImplementationCompiler` codegen path
//! (`flex2/compiler/mxml/gen/ClassDef.vm` + the `ClassDefLib.vm`
//! `emit*` macros it calls, fed by `ImplementationCompiler.parse1` →
//! `DocumentBuilder` → `MxmlDocument`) for the parser subset in
//! [`crate::parser`], following the locked verdict in
//! `docs/workflow/spike-templates.md`: one shared [`Emitter`] (buffer +
//! line counter + line-map log) plus `emit_*` functions over the typed
//! [`crate::dom`] — no Askama, no Tera.
//!
//! Coverage:
//!
//! * Spark factory path (`mxmlContentFactory` / `mxmlContent` +
//!   `_Class_TagN_c()` / `_i()` supporting functions, `temp.document`,
//!   `BindingManager.executeBindings`);
//! * Halo descriptor path (`UIComponentDescriptor` trees +
//!   `setDocumentDescriptor`);
//! * named event-handler methods, 5-argument bindings, `_bindingExprs`
//!   (only with `fx:Binding` tags), `fx:Style` → `_StylesInit`,
//!   `Declarations` hoisting, `Array`/primitives, `fx:Object` literals,
//!   `HTTPService` + `request`;
//! * `mx_internal::_document` wiring, the `IFlexModule` (`moduleFactory`)
//!   branch, and `initialize()`.
//!
//! Skin classes (`media/SkinClass.vm`) live in [`crate::skin`].
//! Everything else in the DOM either maps 1:1 or is skipped loudly
//! (see [`GenError`]).
//!
//! Deliberate simplifications vs `mxmlc` (full list in
//! `docs/workflow/spike-mxml-gen.md`):
//!
//! * no `InterfaceDef.vm` skeleton pass; states beyond `name` use a
//!   shorthand `AddItems` approximation; no companion `WatcherSetupUtil`
//!   / `_binding-generated` files (main-file watcher setup only);
//! * no real line mappings — the DOM carries no line numbers yet (see
//!   `spike-mxml.md` open question 3), so every `embed_text` call site
//!   passes `0` and records nothing.

use crate::dom::Document;
use crate::parser::ParseError;

mod assemble;
mod attr_embed;
pub use attr_embed::{SplashEmbedCarrier, parse_splash_embed};
mod bindings;
pub(crate) mod builder_dispatch;
pub(crate) mod builder_state;
mod components;
mod contiguous;
mod descriptor;
mod document;
mod emitter;
mod explicit_states;
mod exprs;
mod factory;
mod font_embed;
pub(crate) mod genco_render;
pub mod header;
pub mod interface;
mod layers;
pub(crate) use layers::{FlatChild, LayerInfo, flatten};
mod event_attrs;
mod manifest;
mod manifest_tables;
mod mx_manifest_tables;
mod mx_manifest_tables2;
pub use scope::is_valid_identifier;

pub use event_attrs::EVENT_ATTRS;
pub use manifest::{
    child_component_class, is_named_property_tag, resolve_tag_class, rpc_operation_class,
    service_tag, state_tag,
};
mod model_lookup;
pub use names::{binding_dest_type, color_value, is_assignable_to, is_subclass_of};
mod model;
mod names;
mod renderers;
mod reparent;
mod repeater;
mod scaffold;
mod scope;
pub(crate) mod script_scan;
mod states;
mod states_override;
mod states_validate;
mod style_values;
pub(crate) mod text_runs;
mod validate;
pub(crate) mod validate_default;
pub(crate) mod validate_text;
mod validate_text_content;
mod values;

pub use values::{is_binding_expression, is_two_way_binding_expression, parse_string_list};

pub use contiguous::document_contiguity;
pub use document::{no_default_root_errors, root_default_errors};
pub(crate) use emitter::Emitter;
pub use emitter::LineMapping;
pub use model::{
    ComponentInfo, ComponentModel, DeprecatedInfo, FontFaceInfo, PropertyInfo, ValidationError,
};
pub use renderers::GeneratedUnit;
pub(crate) use scope::{
    Codegen, ContentSibling, EventMethod, PendingBinding, StateSpecific, StyleBlock, SupportDef,
    SupportEntry, TwoWayDest, content_sibling_id,
};

/// Codegen failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GenError {
    /// Input failed to parse (tests use [`parse_and_generate`]).
    ///
    /// `{0}` rather than `#[error(transparent)]`: the manual impl reported
    /// no `source()`, and that stays unchanged.
    #[error("{0}")]
    Parse(ParseError),
    /// A language node the emitter has no `emit_*` for. `production` is
    /// the `Grammar.jj` production name, matching [`ParseError`] style.
    #[error("unsupported codegen for <{element}> ({production} has no emitter)")]
    Unsupported {
        element: String,
        production: &'static str,
    },
    /// No ActionScript class is known for this tag. The real compiler
    /// resolves these through manifests + the builder/type-table phase;
    /// the spike only knows the built-in table in [`component_class`].
    #[error("cannot resolve component type for <{qualified}>")]
    UnresolvedType { qualified: String },
    /// Root in an MXML 1/2 macromedia namespace (`checkMxmlNamespace`,
    /// `InterfaceCompiler.java:667-678`; catalog :438).
    #[error(
        "unsupported MXML namespace found ('{namespace}'). Please use the MXML namespace 'http://ns.adobe.com/mxml/2009' for MXML 2 source code."
    )]
    WrongMxmlNamespace { namespace: String },
    /// Unlocatable root base class (`InterfaceCompiler.BaseClassNotFound`):
    /// `parse2` logs it when `getClassInfo(superClass)` is null;
    /// `class_name` is the file-stem component class, `base_class_name`
    /// the root tag's bare local name.
    #[error(
        "Unable to locate specified base class '{base_class_name}' for component class '{class_name}'."
    )]
    BaseClassNotFound {
        class_name: String,
        base_class_name: String,
    },
    /// An `id` (or state/group name) is not a valid ActionScript
    /// identifier. Mirrors `mxml.InterfaceCompiler.InvalidIdentifier`
    /// (`'${id}' is not a valid identifier.`): `InterfaceCompiler`
    /// `registerVariable` checks `TextParser.isValidIdentifier` first.
    #[error("'{id}' is not a valid identifier.")]
    InvalidIdentifier { id: String, line: u32 },
    /// An `id` was declared twice. Mirrors
    /// `mxml.InterfaceCompiler.IdentifierUsedMoreThanOnce`
    /// (`identifier '${id}' used more than once.`).
    #[error("identifier '{id}' used more than once.")]
    IdentifierUsedMoreThanOnce { id: String, line: u32 },
    /// An `id` matches the component class name. Mirrors
    /// `mxml.InterfaceCompiler.IdentifierMatchesClassName`
    /// (`'${name}': identifier and class may not have the same name.`).
    #[error("'{name}': identifier and class may not have the same name.")]
    IdentifierMatchesClassName { name: String, line: u32 },
    /// A Flex 4 `<s:State>` with explicit children/overrides. Mirrors
    /// `mxml.builder.ComponentBuilder.InvalidOverrideDeclaration`
    /// (`State overrides may no longer be explicitly declared. The
    /// legacy states syntax has been deprecated.`).
    #[error(
        "State overrides may no longer be explicitly declared. The legacy states syntax has been deprecated."
    )]
    InvalidOverrideDeclaration { line: u32 },
    /// A service (`HTTPService`, `RemoteObject`, `WebService`) outside
    /// `<Declarations>` at the document root. Mirrors
    /// `mxml.builder.DocumentBuilder.NestedDeclaration`
    /// (`'${declaration}' declaration must be contained within the
    /// `<Declarations>` tag since it does not implement
    /// `'mx.core.IUIComponent'.`).
    #[error(
        "'{declaration}' declaration must be contained within the <Declarations> tag since it does not implement 'mx.core.IUIComponent'."
    )]
    NestedDeclaration { declaration: String, line: u32 },
    /// Accumulated attribute/initializer validation diagnostics. The
    /// lowering collects every violation (reference reports each use
    /// site) instead of bailing on the first; the driver renders them
    /// with source excerpts.
    #[error("{}", validation_errors_text(errors))]
    Validation { errors: Vec<model::ValidationError> },
}

/// One message per validation error, newline-separated (empty for none).
/// The manual `Display` impl wrote the first message plain and prefixed
/// every later one with `writeln!`.
fn validation_errors_text(errors: &[model::ValidationError]) -> String {
    let mut out = String::new();
    for (index, error) in errors.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        out.push_str(&error.message);
    }
    out
}

impl From<ParseError> for GenError {
    fn from(e: ParseError) -> Self {
        GenError::Parse(e)
    }
}

/// What class to generate. Package/class normally derive from the source
/// path (`DocumentInfo`: package from relative path, class from short
/// name); the spike takes them explicitly since there is no compiler
/// context yet.
///
/// `source_path` feeds the `Source:` header line in the generated
/// class file. The header carries no timestamp, so generation is
/// deterministic for a given input.
/// Caller-supplied answer to "does a compilable file provide this
/// package-form class?" (`fxg.views.x0` → an `.fxg`/`.as`/`.mxml` on the
/// source path). Only consulted for child tags under a package-form
/// namespace; without it those tags stay unresolvable (the single-document
/// gen cannot see the file system).
#[derive(Clone)]
pub struct PackageClassCheck(std::sync::Arc<dyn Fn(&str) -> bool + Send + Sync>);

impl PackageClassCheck {
    /// Wrap a resolvability test.
    #[must_use]
    pub fn new(check: impl Fn(&str) -> bool + Send + Sync + 'static) -> Self {
        Self(std::sync::Arc::new(check))
    }

    /// `true` when the caller reports `class` as provided.
    #[must_use]
    pub fn provides(&self, class: &str) -> bool {
        (self.0)(class)
    }
}

impl std::fmt::Debug for PackageClassCheck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PackageClassCheck")
    }
}

/// Source-text resolver for string-valued renderer MXML classes.
#[allow(
    clippy::type_complexity,
    reason = "shared source-text resolver callback for MXML renderer classes"
)]
#[derive(Clone)]
pub struct RendererSource(std::sync::Arc<dyn Fn(&str) -> Option<String> + Send + Sync>);

impl RendererSource {
    #[must_use]
    pub fn new(check: impl Fn(&str) -> Option<String> + Send + Sync + 'static) -> Self {
        Self(std::sync::Arc::new(check))
    }

    #[must_use]
    pub fn resolve(&self, class: &str) -> Option<String> {
        (self.0)(class)
    }
}

impl std::fmt::Debug for RendererSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RendererSource")
    }
}

#[derive(Debug, Clone)]
pub struct GenOptions {
    pub package: String,
    pub class_name: String,
    pub source_path: String,
    /// Package-form child resolution (see [`PackageClassCheck`]); `None`
    /// keeps the reference's single-document rejection.
    pub package_classes: Option<PackageClassCheck>,
    /// Component type table for attribute validation (`None` keeps the
    /// unchecked spike behavior: every attribute lowers blindly).
    pub component_model: Option<std::sync::Arc<dyn model::ComponentModel>>,
    /// Absolute path of the MXML document for `@font-face` embed
    /// params (`_file`/`_resolvedSource` + the mangled-name hash).
    /// `None` keeps the legacy reduced embed params.
    pub embed_base: Option<String>,
    /// Source-text resolver for string-valued `itemRenderer` classes
    /// (`MyRenderer` → the MXML text on the source path).
    pub renderer_source: Option<RendererSource>,
    /// Companion renderer class: suppress ambient style-init scaffolding
    /// (the reference renderer classes don't emit it).
    pub renderer: bool,
    /// Inline-companion host class qname (`DocumentNode.
    /// inlineDocumentNode`): the generated class declares a real
    /// `outerDocument` member of this type (`None` for ordinary and
    /// named-renderer documents).
    pub inline_outer: Option<String>,
    /// The document is the compile target (`MxmlDocument.getIsMain()`),
    /// which gates `_StylesInit` for Flex applications.
    pub main_document: bool,
    /// Compiling against `airglobal.swc`
    /// (`CompilerConfiguration.getCompilingForAIR`): seeds the AIR-only
    /// implicit imports (`InterfaceCompiler.java:742,760`).
    pub compiling_for_air: bool,
}

impl GenOptions {
    #[must_use]
    pub fn new(package: &str, class_name: &str) -> Self {
        GenOptions {
            package: package.to_string(),
            class_name: class_name.to_string(),
            source_path: String::new(),
            package_classes: None,
            component_model: None,
            embed_base: None,
            renderer_source: None,
            renderer: false,
            inline_outer: None,
            main_document: true,
            compiling_for_air: false,
        }
    }

    /// Mark a secondary MXML document (not the compile target).
    #[must_use]
    pub fn with_secondary_document(mut self) -> Self {
        self.main_document = false;
        self
    }

    /// Set the absolute document path used for `@font-face` embed
    /// params and the embed-name hash suffix.
    #[must_use]
    pub fn with_embed_base(mut self, path: &str) -> Self {
        self.embed_base = Some(path.to_string());
        self
    }

    /// Let package-form child tags resolve through `check`.
    #[must_use]
    pub fn with_package_classes(mut self, check: PackageClassCheck) -> Self {
        self.package_classes = Some(check);
        self
    }

    /// Set the `Source:` header line in the generated class file.
    #[must_use]
    pub fn with_source(mut self, source_path: &str) -> Self {
        self.source_path = source_path.to_string();
        self
    }

    /// Mark the compile as targeting AIR (airglobal on the external
    /// path): seeds the AIR-only implicit imports.
    #[must_use]
    pub fn with_compiling_for_air(mut self, air: bool) -> Self {
        self.compiling_for_air = air;
        self
    }
}

/// Generated AS3 plus its (possibly empty) line map.
#[derive(Debug, Clone)]
pub struct Generated {
    pub code: String,
    pub line_map: Vec<LineMapping>,
    /// Simple property-chain watcher specs for the companion
    /// `_WatcherSetupUtil` unit, when every binding is a plain dotted
    /// path (optionally with one trailing `[index]` segment) the
    /// template shape covers; `None` keeps the skeleton util.
    pub watcher_chains: Option<Vec<(usize, Vec<String>)>>,
    /// The document carries data bindings, so Java's
    /// `DataBindingExtension` generates the `_WatcherSetupUtil`
    /// companion at host generate time
    /// (`DataBindingExtension.java:153-160`: generated when the
    /// binding-info list is non-empty, added via
    /// `CompilationUnit.addGeneratedSources`). Identity signal for
    /// watcher presence; consumers must not re-derive it from the
    /// generated text.
    pub has_bindings: bool,
    /// `@font-face` declarations collected from style blocks (loader
    /// `info()` fonts entry, `PreLink` DefineFont list parity).
    pub fonts: Vec<FontFaceInfo>,
    /// Additional generated component classes (inline `fx:Component`
    /// renderers and source-path renderer MXML documents).
    pub extra_units: Vec<GeneratedUnit>,
    /// Bare class names written for class-ref-typed values (e.g. a
    /// `skinClass` style). Java `AbstractBuilder.className` imports these,
    /// so the driver records them as link dependencies.
    pub class_refs: Vec<String>,
}

/// Parse MXML and generate AS3 in one step (test convenience).
pub fn parse_and_generate(source: &str, opts: &GenOptions) -> Result<Generated, GenError> {
    let doc = crate::parser::parse(source)?;
    generate(&doc, opts)
}

/// `ImplementationCompiler.generateImplementation` for the spike subset:
/// DOM → AS3 class text.
pub fn generate(doc: &Document, opts: &GenOptions) -> Result<Generated, GenError> {
    let mut r#gen = Codegen::new(opts);
    r#gen.emit_document(doc)?;
    if !r#gen.validation_errors.is_empty() {
        return Err(GenError::Validation {
            errors: std::mem::take(&mut r#gen.validation_errors),
        });
    }
    Ok(r#gen.assemble())
}
