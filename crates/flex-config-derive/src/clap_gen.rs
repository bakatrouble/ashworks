//! Clap codegen: `Args` + `FromArgMatches` impls from field specs.
//! Mirrors what clap's own derive emits for the covered field shapes:
//! `SetTrue` bools, optional-value bools (Java pattern), single-value
//! scalars, `Append` repeatables, `PossibleValuesParser` enums.

use proc_macro2::TokenStream;
use quote::quote;

use crate::model::{FieldSpec, Kind, NumArgs};

fn arg_expr(spec: &FieldSpec) -> TokenStream {
    let id = spec.ident.to_string();
    let mut expr = quote!(::clap::Arg::new(#id));
    if !spec.compat.is_empty() {
        let compat = &spec.compat;
        expr = quote!(#expr.long(#compat));
        if !spec.gnu.is_empty() && spec.gnu != spec.compat {
            let gnu = &spec.gnu;
            expr = quote!(#expr.alias(#gnu));
        }
        for alias in &spec.aliases {
            if !alias.is_empty() && *alias != spec.compat && *alias != spec.gnu {
                expr = quote!(#expr.alias(#alias));
            }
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
        Kind::FlagBool => quote!(#expr.action(::clap::ArgAction::SetTrue)),
        Kind::OptBool => quote!(#expr
            .value_parser(::clap::value_parser!(bool))
            .num_args(0..=1)
            .require_equals(true)
            .default_missing_value("true")),
        Kind::OptString => opt_string_expr(spec, expr),
        Kind::OptPath => {
            quote!(#expr.value_parser(::clap::value_parser!(::std::path::PathBuf)))
        }
        Kind::VecString => {
            let range = spec.num_args.unwrap_or(NumArgs::Exact1).tokens();
            quote!(#expr.num_args(#range).action(::clap::ArgAction::Append))
        }
        Kind::OptVec => {
            let range = spec.num_args.unwrap_or(NumArgs::OneTo2).tokens();
            quote!(#expr.num_args(#range).action(::clap::ArgAction::Append))
        }
    };
    expr
}

/// `Option<String>` arm: possible-values parser, plus the
/// bare-flag form when `default_missing` is set (`num_args` from
/// the spec, default 0..=1; value only via `=` so a following
/// positional is never consumed).
fn opt_string_expr(spec: &FieldSpec, expr: TokenStream) -> TokenStream {
    let mut expr = if spec.possible.is_empty() {
        expr
    } else {
        let values = &spec.possible;
        quote!(#expr.value_parser(
            ::clap::builder::PossibleValuesParser::new([#(#values),*])
        ))
    };
    if let Some(missing) = &spec.default_missing {
        let range = spec.num_args.unwrap_or(NumArgs::UpTo1).tokens();
        expr = quote!(#expr.num_args(#range)
            .require_equals(true)
            .default_missing_value(#missing));
    } else if let Some(range) = spec.num_args {
        // `num_args = "0..=1"` without `default_missing` is compc's
        // accepted-and-ignored toggle shape (`-strict`, `-benchmark`,
        // `-verbose-stacktraces`): a bare occurrence carries no
        // value, a space/`=` value is taken as-is, and a second
        // occurrence is still a single-set error.
        let range = range.tokens();
        expr = quote!(#expr.num_args(#range));
    }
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
        impl ::clap::Args for #name {
            fn augment_args(cmd: ::clap::Command) -> ::clap::Command {
                #augment_body
            }
            fn augment_args_for_update(cmd: ::clap::Command) -> ::clap::Command {
                Self::augment_args(cmd)
            }
        }
        impl ::clap::FromArgMatches for #name {
            fn from_arg_matches(
                matches: &::clap::ArgMatches,
            ) -> ::core::result::Result<Self, ::clap::Error> {
                Ok(Self { #(#fields),* })
            }
            fn update_from_arg_matches(
                &mut self,
                matches: &::clap::ArgMatches,
            ) -> ::core::result::Result<(), ::clap::Error> {
                let __new = Self::from_arg_matches(matches)?;
                #(#updates)*
                Ok(())
            }
        }
    }
}
