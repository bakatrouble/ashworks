//! `FlexConfig` proc-macro derive (FLEX-152): one annotated struct
//! definition generates, at compile time, the clap `Args` /
//! `FromArgMatches` integration, the serde (TOML) surface, and the
//! `flex_config::group::FlexConfigGroup` glue (field metadata,
//! layered merge, env fill). See `docs/workflow/config-crate.md` for
//! the attribute vocabulary (`#[flex(...)]` keys) and codegen targets.
//!
//! Codegen targets: generated code names `::clap`, `::serde`, and
//! `::flex_config::group` — the consumer must depend on `clap`,
//! `serde`, and `flex-config` alongside this crate. That split is
//! forced by Rust: a proc-macro crate may export only proc-macro
//! functions, so this crate cannot provide the runtime types,
//! traits, or `clap`/`serde` re-exports that generated code names
//! (any other `pub` item is a hard rustc error). The generic
//! runtime support (argv normalization, `FieldMeta`/`FlexConfigGroup`,
//! `split_multi`) therefore lives in the pre-existing `flex-config`
//! crate; the setting definitions live in their consumer
//! (`mxmlc-cli`). There is no separate runtime crate.

mod clap_gen;
mod glue_gen;
mod model;
mod option_def_gen;
mod serde_gen;

use proc_macro::TokenStream;
use quote::quote;

/// Derive generating clap + serde + merge glue for a config group.
/// Every field must carry `#[flex(...)]` (see `model::FlexArgs`).
#[proc_macro_derive(FlexConfig, attributes(flex))]
pub fn flex_config(input: TokenStream) -> TokenStream {
    match expand(input) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

fn expand(input: TokenStream) -> syn::Result<proc_macro2::TokenStream> {
    let input: syn::DeriveInput = syn::parse2(input.into())?;
    let specs = model::parse_input(&input)?;
    let name = &input.ident;
    let clap_impls = clap_gen::gen_clap_impls(&specs, name);
    let serde_impls = serde_gen::gen_serde_impls(&specs, name);
    let group_impl = glue_gen::gen_group_impl(&specs, name);
    Ok(quote! {
        #clap_impls
        #serde_impls
        #group_impl
    })
}
