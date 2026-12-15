//! Clap codegen: `Args` + `FromArgMatches` impls from field specs.
//! Mirrors what clap's own derive emits for the covered field shapes:
//! `SetTrue` bools, optional-value bools (Java pattern), single-value
//! scalars, `Append` repeatables, `PossibleValuesParser` enums.

use proc_macro2::TokenStream;
use quote::quote;

use crate::model::{FieldSpec, Kind, NumArgs};

fn arg_expr(spec: &FieldSpec) -> TokenStream {
    let id = spec.ident.to_string();
    let mut expr = quote!(::flex_config_cli::clap::Arg::new(#id));
    if !spec.compat.is_empty() {
        let compat = &spec.compat;
        expr = quote!(#expr.long(#compat));
        if !spec.gnu.is_empty() && spec.gnu != spec.compat {
            let gnu = &spec.gnu;
            expr = quote!(#expr.alias(#gnu));
        }
    }
    if let Some(short) = spec.short {
        expr = quote!(#expr.short(#short));
    }
    if !spec.help.is_empty() {
        let help = &spec.help;
        expr = quote!(#expr.help(#help));
    }
    if let Some(name) = &spec.value_name {
        expr = quote!(#expr.value_name(#name));
    }
    if !spec.value_names.is_empty() {
        let names = &spec.value_names;
        expr = quote!(#expr.value_names([#(#names),*]));
    }
    expr = match spec.kind {
        Kind::FlagBool => quote!(#expr.action(::flex_config_cli::clap::ArgAction::SetTrue)),
        Kind::OptBool => quote!(#expr
            .value_parser(::flex_config_cli::clap::value_parser!(bool))
            .num_args(0..=1)
            .require_equals(true)
            .default_missing_value("true")),
        Kind::OptString => {
            if spec.possible.is_empty() {
                expr
            } else {
                let values = &spec.possible;
                quote!(#expr.value_parser(
                    ::flex_config_cli::clap::builder::PossibleValuesParser::new([#(#values),*])
                ))
            }
        }
        Kind::OptPath => {
            quote!(#expr.value_parser(::flex_config_cli::clap::value_parser!(::std::path::PathBuf)))
        }
        Kind::VecString => {
            let range = spec.num_args.unwrap_or(NumArgs::Exact1).tokens();
            quote!(#expr.num_args(#range).action(::flex_config_cli::clap::ArgAction::Append))
        }
        Kind::OptVec => {
            let range = spec.num_args.unwrap_or(NumArgs::OneTo2).tokens();
            quote!(#expr.num_args(#range).action(::flex_config_cli::clap::ArgAction::Append))
        }
    };
    expr
}

fn extract_expr(spec: &FieldSpec) -> TokenStream {
    let ident = &spec.ident;
    let id = ident.to_string();
    if spec.skip {
        return quote!(::core::default::Default::default());
    }
    match spec.kind {
        Kind::FlagBool => quote!(matches.get_flag(#id)),
        Kind::OptBool => quote!(matches.get_one::<bool>(#id).copied()),
        Kind::OptString => quote!(matches.get_one::<String>(#id).cloned()),
        Kind::OptPath => quote!(matches.get_one::<::std::path::PathBuf>(#id).cloned()),
        Kind::VecString => quote!(
            matches.get_many::<String>(#id).map_or_else(::core::default::Default::default, |values| values.cloned().collect())
        ),
        Kind::OptVec => quote!(
            matches.get_many::<String>(#id).map(|values| values.cloned().collect())
        ),
    }
}

/// Generate `clap::Args` + `clap::FromArgMatches` impls for `name`.
pub fn gen_clap_impls(specs: &[FieldSpec], name: &syn::Ident) -> TokenStream {
    let args: Vec<TokenStream> = specs.iter().filter(|s| !s.skip).map(arg_expr).collect();
    let mut augment_body = quote!(cmd);
    for arg in &args {
        augment_body = quote!(#augment_body.arg(#arg));
    }
    let fields: Vec<TokenStream> = specs
        .iter()
        .map(|spec| {
            let ident = &spec.ident;
            let value = extract_expr(spec);
            quote!(#ident: #value)
        })
        .collect();
    let updates: Vec<TokenStream> = specs
        .iter()
        .filter(|s| !s.skip)
        .map(|spec| {
            let ident = &spec.ident;
            quote!(self.#ident = __new.#ident;)
        })
        .collect();
    quote! {
        impl ::flex_config_cli::clap::Args for #name {
            fn augment_args(cmd: ::flex_config_cli::clap::Command) -> ::flex_config_cli::clap::Command {
                #augment_body
            }
            fn augment_args_for_update(cmd: ::flex_config_cli::clap::Command) -> ::flex_config_cli::clap::Command {
                Self::augment_args(cmd)
            }
        }
        impl ::flex_config_cli::clap::FromArgMatches for #name {
            fn from_arg_matches(
                matches: &::flex_config_cli::clap::ArgMatches,
            ) -> ::core::result::Result<Self, ::flex_config_cli::clap::Error> {
                Ok(Self { #(#fields),* })
            }
            fn update_from_arg_matches(
                &mut self,
                matches: &::flex_config_cli::clap::ArgMatches,
            ) -> ::core::result::Result<(), ::flex_config_cli::clap::Error> {
                let __new = Self::from_arg_matches(matches)?;
                #(#updates)*
                Ok(())
            }
        }
    }
}
