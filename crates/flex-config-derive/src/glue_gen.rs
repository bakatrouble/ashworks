// SPDX-License-Identifier: LGPL-3.0-or-later
//! Glue codegen: `FlexConfigGroup` impl (field metadata const,
//! option-table rows, layered merge, env fill) generated from
//! the same field specs as the clap/serde surfaces, so the
//! surfaces cannot drift. Since FLEX-310 the merge/env bodies
//! dispatch over the emitted `OptionDef` rows at runtime
//! (match on `(id, merge)` / `env`); the per-field arms encode
//! the typed operations, the rows select them.

use proc_macro2::TokenStream;
use quote::quote;

use crate::model::{FieldSpec, Kind};
use crate::option_def_gen::{merge_variant, option_def_entry};

fn meta_entry(spec: &FieldSpec) -> TokenStream {
    let id = spec.ident.to_string();
    let canonical = &spec.canonical;
    let gnu = &spec.gnu;
    let toml = &spec.toml;
    let env = if let Some(name) = &spec.env {
        quote!(::core::option::Option::Some(#name))
    } else {
        quote!(::core::option::Option::None)
    };
    let list = spec.list;
    let skip = spec.skip;
    quote! {
        ::flex_config::group::FieldMeta {
            id: #id,
            canonical: #canonical,
            gnu: #gnu,
            toml: #toml,
            env: #env,
            list: #list,
            skip: #skip,
        }
    }
}

/// One `(id, merge)` dispatch arm with the typed merge op for
/// the field (the pre-FLEX-310 per-field statements, selected
/// by the emitted row's merge rule at runtime).
fn merge_arm(spec: &FieldSpec) -> TokenStream {
    let ident = &spec.ident;
    let id = spec.ident.to_string();
    let variant = syn::Ident::new(merge_variant(spec), proc_macro2::Span::call_site());
    let op = match spec.kind {
        Kind::FlagBool => quote!(self.#ident |= upper.#ident;),
        Kind::VecString => {
            if spec.replace {
                quote! {
                    if !upper.#ident.is_empty() {
                        self.#ident.clone_from(&upper.#ident);
                    }
                }
            } else if spec.union {
                quote! {
                    for __value in &upper.#ident {
                        if !self.#ident.contains(__value) {
                            self.#ident.push(__value.clone());
                        }
                    }
                }
            } else {
                quote!(self.#ident.extend(upper.#ident.iter().cloned());)
            }
        }
        Kind::OptBool | Kind::OptString | Kind::OptPath | Kind::OptVec => quote! {
            if upper.#ident.is_some() {
                self.#ident.clone_from(&upper.#ident);
            }
        },
    };
    quote! {
        (#id, ::flex_config::option_def::Merge::#variant) => { #op }
    }
}

/// One env dispatch arm for a field carrying an `env` name.
fn env_arm(spec: &FieldSpec) -> Option<TokenStream> {
    spec.env.as_ref()?;
    let ident = &spec.ident;
    let id = spec.ident.to_string();
    Some(quote! {
        #id => {
            if let ::core::option::Option::Some(__env) = def.env {
                if let ::core::option::Option::Some(__value) = get(__env) {
                    self.#ident = ::core::option::Option::Some(
                        format!("{__value}{}", def.env_suffix),
                    );
                }
            }
        }
    })
}

/// Generate the `FlexConfigGroup` impl for `name`.
pub fn gen_group_impl(specs: &[FieldSpec], name: &syn::Ident) -> TokenStream {
    let group = name.to_string();
    let metas: Vec<TokenStream> = specs.iter().map(meta_entry).collect();
    let defs: Vec<TokenStream> = specs
        .iter()
        .map(|spec| option_def_entry(spec, &group))
        .collect();
    let arms: Vec<TokenStream> = specs.iter().map(merge_arm).collect();
    let env_arms: Vec<TokenStream> = specs.iter().filter_map(env_arm).collect();
    quote! {
        impl ::flex_config::group::FlexConfigGroup for #name {
            fn field_meta() -> &'static [::flex_config::group::FieldMeta] {
                &[#(#metas),*]
            }
            fn option_defs() -> &'static [::flex_config::option_def::OptionDef] {
                &[#(#defs),*]
            }
            fn merge_over(&mut self, upper: &Self) {
                for def in Self::option_defs() {
                    match (def.id, def.merge) {
                        #(#arms)*
                        _ => {}
                    }
                }
            }
            fn apply_env(&mut self, get: &dyn Fn(&str) -> Option<String>) {
                for def in Self::option_defs() {
                    match def.id {
                        #(#env_arms)*
                        _ => {}
                    }
                }
            }
        }
    }
}
