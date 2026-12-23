//! Serde codegen: hand-emitted `Serialize`/`Deserialize` impls keyed
//! by each field's `toml` name. `Option` fields omit `None` on write;
//! every field defaults on read (missing = `Default::default()`),
//! unknown keys are ignored, duplicate keys last-wins. `skip` fields
//! are absent from both directions.
//!
//! The `#[allow(unused_imports)]` attributes inside the `quote!`
//! templates below are emitted into downstream crates: whether the
//! trait import is unused depends on the downstream struct's
//! fields, so `#[expect]` there would be unfulfilled in downstream
//! crates where the import is used. They stay bare `allow`.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::model::{FieldSpec, Kind};

/// Generate serde impls for `name`.
pub fn gen_serde_impls(specs: &[FieldSpec], name: &syn::Ident) -> TokenStream {
    let serialize_impl = gen_serialize_block(specs, name);
    let deserialize_impl = gen_deserialize_block(specs, name);
    quote! {
        #serialize_impl
        #deserialize_impl
    }
}

fn gen_serialize_block(specs: &[FieldSpec], name: &syn::Ident) -> TokenStream {
    let entries: Vec<TokenStream> = specs
        .iter()
        .filter(|s| !s.skip)
        .map(|spec| {
            let ident = &spec.ident;
            let key = &spec.toml;
            match spec.kind {
                Kind::OptBool | Kind::OptString | Kind::OptPath | Kind::OptVec => quote! {
                    if let ::core::option::Option::Some(value) = &self.#ident {
                        map.serialize_entry(#key, value)?;
                    }
                },
                Kind::FlagBool | Kind::VecString => quote! {
                    map.serialize_entry(#key, &self.#ident)?;
                },
            }
        })
        .collect();
    quote! {
        impl ::serde::Serialize for #name {
            fn serialize<S>(
                &self,
                serializer: S,
            ) -> ::core::result::Result<S::Ok, S::Error>
            where
                S: ::serde::Serializer,
            {
                #[allow(unused_imports)]
                use ::serde::ser::SerializeMap as _;
                let mut map = serializer.serialize_map(::core::option::Option::None)?;
                #(#entries)*
                map.end()
            }
        }
    }
}

fn gen_deserialize_block(specs: &[FieldSpec], name: &syn::Ident) -> TokenStream {
    let inits: Vec<TokenStream> = specs
        .iter()
        .map(|spec| {
            let ident = &spec.ident;
            let local = format_ident!("__{}", ident);
            let ty = &spec.ty;
            quote!(let mut #local: #ty = ::core::default::Default::default();)
        })
        .collect();
    let arms: Vec<TokenStream> = specs
        .iter()
        .filter(|s| !s.skip)
        .map(|spec| {
            let ident = &spec.ident;
            let local = format_ident!("__{}", ident);
            let key = &spec.toml;
            let ty = &spec.ty;
            quote!(#key => { #local = map.next_value::<#ty>()?; })
        })
        .collect();
    let finals: Vec<TokenStream> = specs
        .iter()
        .map(|spec| {
            let ident = &spec.ident;
            let local = format_ident!("__{}", ident);
            quote!(#ident: #local)
        })
        .collect();
    let struct_name = name.to_string();
    quote! {
        impl<'de> ::serde::Deserialize<'de> for #name {
            fn deserialize<D>(deserializer: D) -> ::core::result::Result<Self, D::Error>
            where
                D: ::serde::Deserializer<'de>,
            {
                struct Visitor;
                impl<'de> ::serde::de::Visitor<'de> for Visitor {
                    type Value = #name;
                    fn expecting(
                        &self,
                        formatter: &mut ::core::fmt::Formatter<'_>,
                    ) -> ::core::fmt::Result {
                        formatter.write_str(#struct_name)
                    }
                    fn visit_map<M>(self, mut map: M) -> ::core::result::Result<Self::Value, M::Error>
                    where
                        M: ::serde::de::MapAccess<'de>,
                    {
                        #[allow(unused_imports)]
                        use ::serde::de::MapAccess as _;
                        #(#inits)*
                        while let ::core::option::Option::Some(key) =
                            map.next_key::<String>()?
                        {
                            match key.as_str() {
                                #(#arms)*
                                _ => {
                                    let _ = map.next_value::<
                                        ::serde::de::IgnoredAny,
                                    >()?;
                                }
                            }
                        }
                        Ok(#name { #(#finals),* })
                    }
                }
                deserializer.deserialize_map(Visitor)
            }
        }
    }
}
