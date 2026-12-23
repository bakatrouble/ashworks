//! Input model: parse `#[flex(...)]` per field into [`FieldSpec`].
//!
//! Vocabulary (all keys optional except where noted):
//! - `compat = "..."`: primary long spelling (omit for short-only).
//! - `gnu = "..."`: additional alias long (emitted when != compat).
//! - `aliases = ["...", ...]`: further alias longs (each emitted as
//!   a clap `.alias` when != compat; for 3+-spelling variables).
//! - `canonical = "..."`: Java config-variable name (default compat).
//! - `toml = "..."`: serde/TOML key (default compat).
//! - `env = "..."`, `env_suffix = "..."`: env-layer fallback
//!   (`Option<String>` fields only; never a clap `env` attribute).
//! - `list`: infinite-list variable (metadata + `AmbiguousParse` set).
//! - `union`: merge by dedup-extend instead of plain extend.
//! - `replace`: merge by replacing when the upper layer is non-empty
//!   instead of extending (`Vec<String>` only; `compiler.locale`
//!   plain-layer semantics).
//! - `skip`: no clap arg, no serde entry (invocation state).
//! - `short = 'o'`: short spelling.
//! - `value_name = "..."`, `value_names = ["...", ...]`: help names.
//! - `num_args = "0.."` / `"1..=2"` / `"0..=1"` / `"1.."`: arity
//!   (`Vec<String>` and `Option<Vec<String>>` by kind; `0..=1` also
//!   on `Option<String>` for compc's optional-value toggles).
//! - `default_missing = "..."`: value for a bare flag under
//!   `num_args = "0..=1"` (`Option<String>` fields; implies
//!   `require_equals(true)`).
//! - `possible = ["text", "json", "sarif"]`: `PossibleValuesParser`.

use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;

/// Field shape driving codegen (from the Rust type).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `bool`: `SetTrue` flag.
    FlagBool,
    /// `Option<bool>`: optional-value bool (Java bool pattern).
    OptBool,
    /// `Option<String>`: single value.
    OptString,
    /// `Option<PathBuf>`: single path value.
    OptPath,
    /// `Vec<String>`: repeatable single values.
    VecString,
    /// `Option<Vec<String>>`: one occurrence of 1..=2 values.
    OptVec,
}

/// `num_args` range from the flex string vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumArgs {
    /// `0..`
    From0,
    /// `1..`
    From1,
    /// `0..=1`
    UpTo1,
    /// `1..=2`
    OneTo2,
    /// `1`
    Exact1,
}

impl NumArgs {
    fn parse(text: &str, span: proc_macro2::Span) -> syn::Result<Self> {
        match text {
            "0.." => Ok(Self::From0),
            "1.." => Ok(Self::From1),
            "0..=1" => Ok(Self::UpTo1),
            "1..=2" => Ok(Self::OneTo2),
            "1" => Ok(Self::Exact1),
            other => Err(syn::Error::new(
                span,
                format!(
                    "flex num_args: unsupported range '{other}' (use 0.., 1.., 0..=1, 1..=2 or 1)"
                ),
            )),
        }
    }

    /// Token form for `Arg::num_args(...)`.
    #[must_use]
    pub fn tokens(self) -> TokenStream {
        match self {
            Self::From0 => quote!(0..),
            Self::From1 => quote!(1..),
            Self::UpTo1 => quote!(0..=1),
            Self::OneTo2 => quote!(1..=2),
            Self::Exact1 => quote!(1),
        }
    }
}

/// One parsed field (cross-surface facts in one place).
#[expect(
    clippy::struct_excessive_bools,
    reason = "list/union/replace/skip are independent per-field merge/surface flags, not a state machine"
)]
pub struct FieldSpec {
    /// Field identifier (also the clap arg id).
    pub ident: syn::Ident,
    /// Rust field type (for serde `next_value::<T>`).
    pub ty: syn::Type,
    /// Shape driving clap/merge codegen.
    pub kind: Kind,
    /// Primary long spelling, empty for short-only fields.
    pub compat: String,
    /// Alias long spelling (empty = none beyond compat).
    pub gnu: String,
    /// Further alias long spellings (excluding compat/gnu).
    pub aliases: Vec<String>,
    /// Java config-variable name.
    pub canonical: String,
    /// Serde/TOML key.
    pub toml: String,
    /// Env fallback variable name, if any.
    pub env: Option<String>,
    /// Appended to the env value before assignment.
    pub env_suffix: String,
    /// Infinite-list variable.
    pub list: bool,
    /// Merge by union (dedup extend).
    pub union: bool,
    /// Merge by replacing with a non-empty upper layer.
    pub replace: bool,
    /// No clap arg / no serde entry.
    pub skip: bool,
    /// Short spelling, if any.
    pub short: Option<char>,
    /// Single value name for help.
    pub value_name: Option<String>,
    /// Multi value names for help.
    pub value_names: Vec<String>,
    /// Arity override (kind defaults apply when absent).
    pub num_args: Option<NumArgs>,
    /// Bare-flag default value (`default_missing_value`).
    pub default_missing: Option<String>,
    /// Possible values (`PossibleValuesParser`).
    pub possible: Vec<String>,
    /// Doc-comment text (clap help).
    pub help: String,
}

/// Raw `#[flex(...)]` body before kind/default resolution.
#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "list/union/replace/skip are independent per-field merge/surface flags, not a state machine"
)]
struct FlexAttrFields {
    compat: Option<String>,
    gnu: Option<String>,
    aliases: Vec<String>,
    canonical: Option<String>,
    toml: Option<String>,
    env: Option<String>,
    env_suffix: Option<String>,
    list: bool,
    union: bool,
    replace: bool,
    skip: bool,
    short: Option<char>,
    value_name: Option<String>,
    value_names: Vec<String>,
    num_args: Option<String>,
    default_missing: Option<String>,
    possible: Vec<String>,
}

impl Parse for FlexAttrFields {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let mut args = Self::default();
        while !input.is_empty() {
            let key: syn::Ident = input.parse()?;
            let name = key.to_string();
            if input.peek(syn::Token![=]) {
                input.parse::<syn::Token![=]>()?;
                match name.as_str() {
                    "short" => {
                        args.short = Some(input.parse::<syn::LitChar>()?.value());
                    }
                    "value_names" | "possible" | "aliases" => {
                        let values = parse_string_list(input)?;
                        match name.as_str() {
                            "value_names" => args.value_names = values,
                            "aliases" => args.aliases = values,
                            _ => args.possible = values,
                        }
                    }
                    "compat" | "gnu" | "canonical" | "toml" | "env" | "env_suffix"
                    | "value_name" | "num_args" | "default_missing" => {
                        let value = input.parse::<syn::LitStr>()?.value();
                        match name.as_str() {
                            "compat" => args.compat = Some(value),
                            "gnu" => args.gnu = Some(value),
                            "canonical" => args.canonical = Some(value),
                            "toml" => args.toml = Some(value),
                            "env" => args.env = Some(value),
                            "env_suffix" => args.env_suffix = Some(value),
                            "value_name" => args.value_name = Some(value),
                            "num_args" => args.num_args = Some(value),
                            _ => args.default_missing = Some(value),
                        }
                    }
                    other => {
                        return Err(syn::Error::new(
                            key.span(),
                            format!("flex: unknown key '{other}'"),
                        ));
                    }
                }
            } else {
                match name.as_str() {
                    "list" => args.list = true,
                    "union" => args.union = true,
                    "replace" => args.replace = true,
                    "skip" => args.skip = true,
                    other => {
                        return Err(syn::Error::new(
                            key.span(),
                            format!(
                                "flex: unknown flag '{other}' (expected list, union, replace or skip)"
                            ),
                        ));
                    }
                }
            }
            if input.peek(syn::Token![,]) {
                input.parse::<syn::Token![,]>()?;
            }
        }
        Ok(args)
    }
}

fn parse_string_list(input: ParseStream<'_>) -> syn::Result<Vec<String>> {
    let content;
    syn::bracketed!(content in input);
    let mut values = Vec::new();
    while !content.is_empty() {
        values.push(content.parse::<syn::LitStr>()?.value());
        if content.peek(syn::Token![,]) {
            content.parse::<syn::Token![,]>()?;
        }
    }
    Ok(values)
}

fn classify(ty: &syn::Type) -> syn::Result<Kind> {
    let text: String = quote!(#ty)
        .to_string()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    match text.as_str() {
        "bool" => Ok(Kind::FlagBool),
        "Option<bool>" => Ok(Kind::OptBool),
        "Option<String>" => Ok(Kind::OptString),
        "Vec<String>" => Ok(Kind::VecString),
        "Option<Vec<String>>" => Ok(Kind::OptVec),
        _ if text.starts_with("Option<") && text.contains("PathBuf") => Ok(Kind::OptPath),
        _ => Err(syn::Error::new(
            ty.span(),
            format!(
                "flex: unsupported field type '{text}' (supported: bool, Option<bool>, Option<String>, Option<PathBuf>, Vec<String>, Option<Vec<String>>)"
            ),
        )),
    }
}

fn doc_help(attrs: &[syn::Attribute]) -> String {
    let mut lines: Vec<String> = Vec::new();
    for attr in attrs {
        if !attr.path().is_ident("doc") {
            continue;
        }
        if let syn::Meta::NameValue(pair) = &attr.meta
            && let syn::Expr::Lit(expr) = &pair.value
            && let syn::Lit::Str(lit) = &expr.lit
        {
            lines.push(lit.value().trim().to_string());
        }
    }
    lines.join("\n").trim().to_string()
}

/// Parse the derive input into field specs (compile-time source of truth).
pub fn parse_input(input: &syn::DeriveInput) -> syn::Result<Vec<FieldSpec>> {
    let syn::Data::Struct(data) = &input.data else {
        return Err(syn::Error::new(
            input.ident.span(),
            "FlexConfig derive requires a struct with named fields",
        ));
    };
    let syn::Fields::Named(fields) = &data.fields else {
        return Err(syn::Error::new(
            input.ident.span(),
            "FlexConfig derive requires a struct with named fields",
        ));
    };
    let mut specs = Vec::new();
    for field in &fields.named {
        let ident = field
            .ident
            .clone()
            .ok_or_else(|| syn::Error::new(field.ty.span(), "flex: field must be named"))?;
        let flex_attr = field
            .attrs
            .iter()
            .find(|attr| attr.path().is_ident("flex"))
            .ok_or_else(|| {
                syn::Error::new(
                    ident.span(),
                    format!("flex: field '{ident}' must carry #[flex(...)]"),
                )
            })?;
        let args: FlexAttrFields = flex_attr.parse_args()?;
        let kind = classify(&field.ty)?;
        if args.env.is_some() && kind != Kind::OptString {
            return Err(syn::Error::new(
                ident.span(),
                "flex: env/env_suffix are supported on Option<String> fields only",
            ));
        }
        if args.union && kind != Kind::VecString {
            return Err(syn::Error::new(
                ident.span(),
                "flex: union is supported on Vec<String> fields only",
            ));
        }
        if args.replace && kind != Kind::VecString {
            return Err(syn::Error::new(
                ident.span(),
                "flex: replace is supported on Vec<String> fields only",
            ));
        }
        if args.union && args.replace {
            return Err(syn::Error::new(
                ident.span(),
                "flex: union and replace are mutually exclusive",
            ));
        }
        if !args.possible.is_empty() && kind != Kind::OptString {
            return Err(syn::Error::new(
                ident.span(),
                "flex: possible is supported on Option<String> fields only",
            ));
        }
        if args.default_missing.is_some() && kind != Kind::OptString {
            return Err(syn::Error::new(
                ident.span(),
                "flex: default_missing is supported on Option<String> fields only",
            ));
        }
        let compat = args.compat.unwrap_or_default();
        let gnu = args.gnu.unwrap_or_else(|| compat.clone());
        let canonical = args.canonical.unwrap_or_else(|| compat.clone());
        let toml = args.toml.unwrap_or_else(|| compat.clone());
        let num_args = match &args.num_args {
            Some(text) => Some(NumArgs::parse(text, ident.span())?),
            None => None,
        };
        specs.push(FieldSpec {
            ident,
            ty: field.ty.clone(),
            kind,
            compat,
            gnu,
            aliases: args.aliases,
            canonical,
            toml,
            env: args.env,
            env_suffix: args.env_suffix.unwrap_or_default(),
            list: args.list,
            union: args.union,
            replace: args.replace,
            skip: args.skip,
            short: args.short,
            value_name: args.value_name,
            value_names: args.value_names,
            num_args,
            default_missing: args.default_missing,
            possible: args.possible,
            help: doc_help(&field.attrs),
        });
    }
    Ok(specs)
}
