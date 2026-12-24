//! Class-level `[Embed]` fixtures through the public pass entry
//! points (Java `EmbedEvaluator` classdef branch).

use crate::helpers::types_of;
use ash_as3::ast::{ClassDef, Metadata, Program};
use ash_as3::embed::EmbedExtension;
use ash_as3::passes::{Extension, Level};

fn class_embed_program(
    name: &str,
    package: &str,
    super_class: &str,
    metadata: Vec<Metadata>,
) -> Program {
    Program {
        classes: vec![ClassDef {
            name: name.into(),
            package: package.into(),
            attrs: vec!["public".into()],
            super_class: Some(super_class.into()),
            metadata,
            interfaces: vec![],
            imports: vec![],
            members: vec![],
            bindings: vec![],
        }],
    }
}

fn embed_meta(args: &[(&str, &str)]) -> Metadata {
    Metadata {
        id: "Embed".into(),
        args: args
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        positional: vec![],
    }
}

#[test]
fn class_level_binary_embed_stages_asset_bound_to_class() {
    // Java `EmbedEvaluator` classdef branch: a `[Embed]` on a
    // `ByteArrayAsset` subclass stages the binary asset against
    // the class itself, generating no carrier subclass.
    let mut program = class_embed_program(
        "HighlightFilter",
        "",
        "mx.core.ByteArrayAsset",
        vec![embed_meta(&[
            ("source", "/_assets/filter.bin"),
            ("mimeType", "application/octet-stream"),
        ])],
    );
    let types = types_of(&program);
    let mut ext = EmbedExtension::new();
    assert!(ext.parse1(&mut program, &types).is_empty());
    assert!(
        ext.parse2(&mut program, &types).is_empty(),
        "{:?}",
        ext.assets
    );
    assert_eq!(ext.assets.len(), 1);
    let asset = &ext.assets[0];
    assert_eq!(asset.asset_class, "HighlightFilter");
    assert_eq!(asset.source, "/_assets/filter.bin");
    assert_eq!(asset.kind, ash_as3::embed::DefineKind::BinaryData);
    assert!(ext.generated.is_empty(), "{:?}", ext.generated);
    // `ByteArrayAsset` derives from `ByteArray`: no compat warning,
    // and no synthetic duplicate class materializes.
    assert!(ext.generate(&mut program, &types).is_empty());
    assert_eq!(program.classes.len(), 1);
}

#[test]
fn class_level_png_embed_incompatible_super_warns_in_generate() {
    let mut program = class_embed_program(
        "EmbedClass",
        "",
        "Sprite",
        vec![embed_meta(&[("source", "assets/pixel.png")])],
    );
    let types = types_of(&program);
    let mut ext = EmbedExtension::new();
    assert!(ext.parse2(&mut program, &types).is_empty());
    assert_eq!(ext.assets.len(), 1);
    assert_eq!(ext.assets[0].asset_class, "EmbedClass");
    assert_eq!(ext.assets[0].kind, ash_as3::embed::DefineKind::Bits);
    let diags = ext.generate(&mut program, &types);
    assert!(
        diags
            .iter()
            .any(|d| d.level == Level::Warning && d.msg.contains("incompatible")),
        "{diags:?}"
    );
}

#[test]
fn exclude_class_carrier_is_not_restaged() {
    // Generated `EmbedClass.vm` carriers (`[ExcludeClass]` +
    // `[Embed]`) ride their host variable's asset row; the
    // class-level branch must not stage them a second time.
    let mut program = class_embed_program(
        "Main_icon",
        "com.example",
        "mx.core.BitmapAsset",
        vec![
            Metadata::plain("ExcludeClass"),
            embed_meta(&[("source", "assets/icon.png")]),
        ],
    );
    let types = types_of(&program);
    let mut ext = EmbedExtension::new();
    assert!(ext.parse2(&mut program, &types).is_empty());
    assert!(ext.assets.is_empty(), "{:?}", ext.assets);
}

#[test]
fn class_level_pbj_generates_bytearray_carrier() {
    let mut program = class_embed_program(
        "MyShader",
        "com.example",
        "flash.display.Shader",
        vec![embed_meta(&[
            ("source", "shader.pbj"),
            ("mimeType", "application/x-pbj"),
        ])],
    );
    let types = types_of(&program);
    let mut ext = EmbedExtension::new();
    assert!(ext.parse2(&mut program, &types).is_empty());
    assert_eq!(ext.assets.len(), 1);
    assert_eq!(ext.assets[0].asset_class, "com.example.MyShader");
    assert_eq!(ext.generated.len(), 1);
    let (qname, code) = &ext.generated[0];
    assert_eq!(qname, "com.example.MyShaderByteArray");
    assert!(
        code.contains("public class MyShaderByteArray extends mx.core.ByteArrayAsset"),
        "{code}"
    );
}

#[test]
fn compat_accepts_framework_asset_bases() {
    use ash_as3::embed::DefineKind;
    assert!(check_kind(DefineKind::BinaryData, "mx.core:ByteArrayAsset"));
    assert!(check_kind(DefineKind::Bits, "BitmapAsset"));
    assert!(check_kind(DefineKind::Sound, "mx.core.SoundAsset"));
    assert!(check_kind(DefineKind::Sprite, "flash.display:MovieClip"));
    assert!(!check_kind(DefineKind::Bits, "Sprite"));
}

fn check_kind(kind: ash_as3::embed::DefineKind, base: &str) -> bool {
    ash_as3::embed::check_compat(kind, Some(base)).is_ok()
}
