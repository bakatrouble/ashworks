//! `flex-mxml`: the `MxmlCompiler` pipeline stages done so far:
//! `Grammar.jj` subset parser, typed `dom`, hand-rolled `gen` emitters,
//! and the `SkinClass.vm` skin emitter.
//!
//! Template verdict (locked in `docs/workflow/spike-templates.md`): no
//! template engine — emitters own every byte via `Emitter::push_line`.
//!
//! Status: `dom` + subset parser + DOM→AS3 emitters for the core subset
//! (Spark factory path + Halo descriptor path, named event methods,
//! 5-argument bindings, component instantiation, Script blocks, states
//! with `includeIn`/`excludeFrom`, `fx:Style` → `_StylesInit`,
//! `_document`/`moduleFactory`/`initialize()` wiring). Skin classes via
//! [`skin`]. No builders, no analyzers yet. Grammar coverage:
//! `docs/workflow/spike-mxml.md`; codegen coverage: `spike-mxml-gen.md`.

pub mod dom;
pub mod r#gen;
pub mod parser;
pub mod skin;

pub use dom::{Attribute, Document, Node, PrimitiveKind, Tag};
pub use r#gen::interface::generate_interface;
pub use r#gen::{
    ComponentInfo, ComponentModel, PropertyInfo, ValidationError, child_component_class,
    is_named_property_tag, resolve_tag_class,
};
pub use r#gen::{GenError, GenOptions, Generated, generate, parse_and_generate};
pub use parser::{ParseError, parse, parse_all};

/// Crate identifier, mirroring the Java package family it ports.
pub const CRATE_NAME: &str = "flex-mxml";

/// Placeholder entry point for future MXML compilation.
#[must_use]
pub fn stub() -> &'static str {
    CRATE_NAME
}
