//! Glue codegen: `FlexConfigGroup` impl (field metadata const,
//! layered merge, env fill) generated from the same field specs as
//! the clap/serde surfaces, so the three cannot drift.

use proc_macro2::TokenStream;
use quote::quote;

use crate::model::{FieldSpec, Kind};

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

fn merge_stmt(spec: &FieldSpec) -> TokenStream {
    let ident = &spec.ident;
    match spec.kind {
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
    }
}

fn env_stmt(spec: &FieldSpec) -> TokenStream {
    let Some(env) = &spec.env else {
        return quote!();
    };
    let ident = &spec.ident;
    if spec.env_suffix.is_empty() {
        quote! {
            if let ::core::option::Option::Some(__value) = get(#env) {
                self.#ident = ::core::option::Option::Some(__value);
            }
        }
    } else {
        let suffix = &spec.env_suffix;
        quote! {
            if let ::core::option::Option::Some(__value) = get(#env) {
                self.#ident = ::core::option::Option::Some(format!("{__value}{}", #suffix));
            }
        }
    }
}

/// Generate the `FlexConfigGroup` impl for `name`.
pub fn gen_group_impl(specs: &[FieldSpec], name: &syn::Ident) -> TokenStream {
    let metas: Vec<TokenStream> = specs.iter().map(meta_entry).collect();
    let merges: Vec<TokenStream> = specs.iter().map(merge_stmt).collect();
    let envs: Vec<TokenStream> = specs.iter().map(env_stmt).collect();
    quote! {
        impl ::flex_config::group::FlexConfigGroup for #name {
            fn field_meta() -> &'static [::flex_config::group::FieldMeta] {
                &[#(#metas),*]
            }
            fn merge_over(&mut self, upper: &Self) {
                #(#merges)*
            }
            fn apply_env(&mut self, get: &dyn Fn(&str) -> Option<String>) {
                #(#envs)*
            }
        }
    }
}
