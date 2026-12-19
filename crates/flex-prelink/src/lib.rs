//! `flex-prelink`: the `DependencyPreLink` pass and the generated
//! AS3-class codegen it injects (extracted from
//! `flex-compiler-core` in FLEX-289; see
//! `docs/workflow/arch-review-project.md` section 4a).
//!
//! Java counterparts: `flex2.tools.PreLink` (dependency closure,
//! FlexInit/Styles/resource-module generation) over the
//! [`flex_resolve`] symbol-table seeding. The [`codegen`] tree
//! (FlexInit, styles, loaders, resource bundles) lives here
//! because prelink is its driver-side consumer; the language
//! adapters above this crate reuse the same generators at
//! `generate` time.

pub mod codegen;
pub mod mxml_class;
pub mod prelink;
pub mod report;

pub use prelink::DependencyPreLink;
