// SPDX-License-Identifier: LGPL-3.0-or-later
//! `OptionDef` row emission (FLEX-310 phase 0): derive the
//! runtime option-table rows from the same field specs as the
//! clap/serde/glue surfaces, per the mapping in
//! `docs/workflow/config-option-table.md` §1.1/§4. The mapping
//! mirrors `clap_gen`'s per-kind emission (require_equals,
//! default_missing, num_args defaults) so the rows describe the
//! behavior the generated surfaces already have.

use proc_macro2::TokenStream;
use quote::quote;

use crate::model::{FieldSpec, Kind, NumArgs};

fn value_kind(spec: &FieldSpec) -> TokenStream {
    let path = match spec.kind {
        Kind::FlagBool => "FlagBool",
        Kind::OptBool => "TriBool",
        Kind::OptPath => "SinglePath",
        Kind::VecString => "ListString",
        Kind::OptVec => "PairString",
        Kind::OptString => {
            if spec.default_missing.is_some() {
                "OptionalAutoString"
            } else if spec.num_args == Some(NumArgs::UpTo1) {
                "OptionalString"
            } else {
                "SingleString"
            }
        }
    };
    let ident = syn::Ident::new(path, proc_macro2::Span::call_site());
    quote!(::flex_config::option_def::ValueKind::#ident)
}

fn arity_of(range: Option<NumArgs>) -> TokenStream {
    let path = match range {
        Some(NumArgs::UpTo1) => "OptionalSpace",
        Some(NumArgs::OneTo2) => "OneToTwo",
        Some(NumArgs::From0) => "ZeroOrMore",
        Some(NumArgs::From1) => "OneOrMore",
        _ => "Exact1",
    };
    let ident = syn::Ident::new(path, proc_macro2::Span::call_site());
    quote!(::flex_config::option_def::Arity::#ident)
}

fn arity(spec: &FieldSpec) -> TokenStream {
    match spec.kind {
        Kind::FlagBool | Kind::OptBool => quote!(::flex_config::option_def::Arity::OptionalEquals),
        Kind::OptString => {
            if spec.default_missing.is_some() {
                // clap_gen: require_equals(true) + default_missing.
                quote!(::flex_config::option_def::Arity::OptionalEquals)
            } else {
                arity_of(spec.num_args)
            }
        }
        Kind::OptPath => quote!(::flex_config::option_def::Arity::Exact1),
        Kind::VecString => arity_of(spec.num_args.or(Some(NumArgs::Exact1))),
        Kind::OptVec => arity_of(spec.num_args.or(Some(NumArgs::OneTo2))),
    }
}

/// Merge rule for the row (the same selection `glue_gen`'s
/// merge statements encode).
pub(crate) fn merge_variant(spec: &FieldSpec) -> &'static str {
    if spec.union {
        "UnionList"
    } else if spec.replace {
        "ReplaceListWhenNonEmpty"
    } else if spec.kind == Kind::VecString {
        "ConcatList"
    } else if spec.kind == Kind::FlagBool {
        "OrBool"
    } else {
        "ReplaceScalar"
    }
}

fn merge(spec: &FieldSpec) -> TokenStream {
    let ident = syn::Ident::new(merge_variant(spec), proc_macro2::Span::call_site());
    quote!(::flex_config::option_def::Merge::#ident)
}

fn aliases_of(spec: &FieldSpec) -> Vec<&str> {
    let mut aliases: Vec<&str> = Vec::new();
    if !spec.gnu.is_empty() && spec.gnu != spec.compat {
        aliases.push(&spec.gnu);
    }
    for alias in &spec.aliases {
        if !alias.is_empty() && *alias != spec.compat && *alias != spec.gnu {
            aliases.push(alias);
        }
    }
    aliases
}

fn value_names_of(spec: &FieldSpec) -> Vec<&str> {
    if spec.value_names.is_empty() {
        spec.value_name
            .as_deref()
            .map_or_else(Vec::new, |name| vec![name])
    } else {
        spec.value_names.iter().map(String::as_str).collect()
    }
}

fn opt_str_token(value: Option<&String>) -> TokenStream {
    if let Some(text) = value {
        quote!(::core::option::Option::Some(#text))
    } else {
        quote!(::core::option::Option::None)
    }
}

/// One `OptionDef` literal for `spec` in group `group`.
pub(crate) fn option_def_entry(spec: &FieldSpec, group: &str) -> TokenStream {
    let id = spec.ident.to_string();
    let canonical = &spec.canonical;
    let compat = &spec.compat;
    let aliases = aliases_of(spec);
    let short = if let Some(c) = spec.short {
        quote!(::core::option::Option::Some(#c))
    } else {
        quote!(::core::option::Option::None)
    };
    let kind = value_kind(spec);
    let arity = arity(spec);
    let value_names = value_names_of(spec);
    let default_missing = opt_str_token(spec.default_missing.as_ref());
    let possible = &spec.possible;
    let toml = &spec.toml;
    let env = opt_str_token(spec.env.as_ref());
    let env_suffix = &spec.env_suffix;
    let list = spec.list;
    let merge = merge(spec);
    let skip = spec.skip;
    let help = &spec.help;
    quote! {
        ::flex_config::option_def::OptionDef {
            id: #id,
            canonical: #canonical,
            compat: #compat,
            aliases: &[#(#aliases),*],
            short: #short,
            modern: ::core::option::Option::None,
            group: #group,
            kind: #kind,
            arity: #arity,
            value_names: &[#(#value_names),*],
            default_missing: #default_missing,
            possible: &[#(#possible),*],
            toml: #toml,
            env: #env,
            env_suffix: #env_suffix,
            list: #list,
            merge: #merge,
            skip: #skip,
            help: #help,
        }
    }
}
