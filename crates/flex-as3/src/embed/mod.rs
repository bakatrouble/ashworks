//! Embed pass — `[Embed]` transcoding + asset-class synthesis.
//!
//! Java: `EmbedExtension` (parse1 + parse2 + generate) +
//! `EmbedEvaluator` + `EmbedSkinClassEvaluator` + `EmbedClass.vm`
//! (see `flex2/compiler/as3/EmbedExtension.java`,
//! `EmbedEvaluator.java`, `EmbedClass.vm`).
//!
//! Behavior ported:
//! - parse1 collects class-level `[Embed]` skin-class refs (Java:
//!   `EmbedSkinClassEvaluator`); member-level embeds are left for parse2.
//! - parse2 resolves one asset per `[Embed]` var: the asset class is
//!   named `<ReferenceClass>_<var>` (`_embed_css_`-prefixed vars become
//!   `_class<var>`, since embedded CSS assets share one name no matter
//!   the host class); a `#symbol` suffix splits `source`/`symbol`.
//!   Only `Class`- and `String`-typed vars are supported
//!   (`UnsupportedTypeForEmbed` otherwise); a var that already has an
//!   initializer is left alone (Java only processes
//!   `initializer == null`). `Class` vars get the asset class as their
//!   initializer (`generateClassInitializer`), `String` vars a string
//!   literal of it (`generateStringInitializer`). Deprecated
//!   `flashType`/`flash-type` params are warnings.
//! - One synthetic asset source per embed, shaped like `EmbedClass.vm`
//!   (hand-rolled emitter per `spike-templates.md`; insertion-ordered
//!   param maps, never `HashMap` iteration). Transcoder dispatch itself
//!   (bytes → `DefineTag`) belongs to `flex-media`; the pass records the
//!   resolved [`EmbedAsset`] with its [`DefineKind`] derived from the
//!   source extension.
//! - generate validates each asset: unknown source kinds are errors
//!   (`UnableToTranscode`); a declared asset class whose base is known
//!   and incompatible with the tag kind is a warning
//!   (`IncompatibleAssetClass`, via [`check_compat`]).
//!
//! Gaps: real transcoding (bytes, `DefineTag`s, `unit.assets`) lives in
//! `flex-media`; the `isPublic` (`NonPublicAssetClass`) check needs real
//! access flags, which the mini AST does not model.

use crate::ast::{Member, MethodDef, Program, VarDef};
use crate::passes::{ClassInfo, Diag, Extension, Slot};
use std::collections::HashMap;

mod emit;

/// SWF tag family an embedded source maps to. Mirrors the
/// `defineTag instanceof …` chain in `EmbedExtension.generate`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefineKind {
    Sprite,
    Bits,
    Sound,
    Font,
    Text,
    EditText,
    Shape,
    Button,
    BinaryData,
    Unknown,
}

impl DefineKind {
    /// Transcoder dispatch by file extension (the part of
    /// `EmbedUtil.transcode` this pass models without touching bytes).
    #[must_use]
    pub fn from_source(source: &str) -> Self {
        let ext = source.rsplit('.').next().unwrap_or("").to_lowercase();
        match ext.as_str() {
            "swf" => DefineKind::Sprite,
            "png" | "jpg" | "jpeg" | "gif" => DefineKind::Bits,
            "mp3" => DefineKind::Sound,
            "ttf" | "otf" | "dfont" => DefineKind::Font,
            "txt" | "xml" | "pbj" => DefineKind::BinaryData,
            "svg" => DefineKind::Shape,
            _ => DefineKind::Unknown,
        }
    }

    /// Required superclass of the asset class, mirroring the
    /// `isSubclassOf` checks in `EmbedExtension.generate`.
    #[must_use]
    pub fn required_base(&self) -> &'static str {
        match self {
            DefineKind::Sprite => "flash.display.Sprite",
            DefineKind::Bits => "flash.display.Bitmap or flash.display.BitmapData",
            DefineKind::Sound => "flash.media.Sound",
            DefineKind::Font => "flash.text.Font",
            DefineKind::Text => "flash.display.StaticText",
            DefineKind::EditText => "flash.display.TextField",
            DefineKind::Shape => "flash.display.Shape",
            DefineKind::Button => "flash.display.SimpleButton",
            DefineKind::BinaryData => "flash.utils.ByteArray",
            DefineKind::Unknown => "",
        }
    }

    /// Default `extends` base for the generated asset class (the
    /// framework `*Asset` the transcoder would pick).
    #[must_use]
    pub fn generated_base(&self) -> &'static str {
        match self {
            DefineKind::Bits => "mx.core.BitmapAsset",
            DefineKind::Sound => "mx.core.SoundAsset",
            DefineKind::Font => "mx.core.FontAsset",
            DefineKind::BinaryData => "mx.core.ByteArrayAsset",
            DefineKind::Sprite
            | DefineKind::Text
            | DefineKind::EditText
            | DefineKind::Shape
            | DefineKind::Button
            | DefineKind::Unknown => "mx.core.SpriteAsset",
        }
    }
}

/// Pure compat check behind `EmbedExtension.generate`'s tag chain.
/// `actual_base` is the asset class's declared superclass in colon form
/// (`flash:display:Sprite`); `None` (unknown) passes — Java skips
/// classes it cannot resolve too (`c == null`).
pub fn check_compat(kind: DefineKind, actual_base: Option<&str>) -> Result<(), String> {
    let Some(base) = actual_base else {
        return Ok(());
    };
    let ok = match kind {
        DefineKind::Sprite => base == "flash.display:Sprite",
        DefineKind::Bits => base == "flash.display:Bitmap" || base == "flash.display:BitmapData",
        DefineKind::Sound => base == "flash.media:Sound",
        DefineKind::Font => base == "flash.text:Font",
        DefineKind::Text => base == "flash.display:StaticText",
        DefineKind::EditText => base == "flash.display:TextField",
        DefineKind::Shape => base == "flash.display:Shape",
        DefineKind::Button => base == "flash.display:SimpleButton",
        DefineKind::BinaryData => base == "flash.utils:ByteArray",
        DefineKind::Unknown => true,
    };
    if ok {
        Ok(())
    } else {
        Err(format!("requires {}", kind.required_base()))
    }
}

/// One resolved embed. Mirrors `EmbedData.class2params` + the
/// `TranscodingResults` the parse2 walk feeds to `generateSources`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbedAsset {
    /// Synthetic class name (`<Ref>_<var>`), qualified with the package.
    pub asset_class: String,
    pub package: String,
    pub source: String,
    pub symbol: Option<String>,
    pub kind: DefineKind,
    /// Ordered `[Embed]` params (insertion order, like Java's map).
    pub embed_map: Vec<(String, String)>,
}

/// Java `EmbedExtension` (+`EmbedEvaluator`, `EmbedSkinClassEvaluator`).
pub struct EmbedExtension {
    /// Resolved assets in discovery order.
    pub assets: Vec<EmbedAsset>,
    /// Generated asset sources (`embed_class -> code`), in order.
    pub generated: Vec<(String, String)>,
    /// `unit.expressions` deps (`NameFormatter.toColon` asset names).
    pub type_deps: Vec<String>,
    /// Class-level `[Embed]` refs found in parse1.
    pub class_embeds: Vec<String>,
}

impl EmbedExtension {
    #[must_use]
    pub fn new() -> Self {
        Self {
            assets: vec![],
            generated: vec![],
            type_deps: vec![],
            class_embeds: vec![],
        }
    }
}

impl Default for EmbedExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl Extension for EmbedExtension {
    fn slot(&self) -> Slot {
        Slot::Embed
    }
    fn parse1(&mut self, program: &mut Program, _types: &HashMap<String, ClassInfo>) -> Vec<Diag> {
        // `EmbedSkinClassEvaluator`: class-level `[Embed]` is transcoded
        // in place (no var rewrite); just record it.
        for class in &program.classes {
            if class.metadata.iter().any(|m| m.id == "Embed") {
                self.class_embeds.push(class.name.clone());
            }
        }
        vec![]
    }
    fn parse2(&mut self, program: &mut Program, _types: &HashMap<String, ClassInfo>) -> Vec<Diag> {
        let mut diags = vec![];
        for class in &mut program.classes {
            let pkg = class.package.clone();
            let ref_name = class.name.clone();
            for member in &mut class.members {
                let Member::Var(v) = member else { continue };
                let Some(meta) = v.metadata.iter().find(|m| m.id == "Embed").cloned() else {
                    continue;
                };
                if v.initializer.is_some() {
                    // Java only processes `initializer == null`; a
                    // hand-written initializer wins silently.
                    continue;
                }
                // `name` starts with `_embed_css_` → shared `_class` name.
                let asset_short = if v.name.starts_with("_embed_css_") {
                    format!("_class{}", v.name)
                } else {
                    format!("{ref_name}_{}", v.name)
                };
                let qualified = if pkg.is_empty() {
                    asset_short.clone()
                } else {
                    format!("{pkg}.{asset_short}")
                };
                self.type_deps.push(emit::to_colon(&qualified));
                // Ordered params; `source` may carry `#symbol`.
                let mut embed_map: Vec<(String, String)> = vec![];
                let mut source: Option<String> = None;
                let mut symbol: Option<String> = None;
                for (k, val) in &meta.args {
                    if k == "source" {
                        let (s, sym) = emit::split_symbol(val);
                        source = Some(s);
                        symbol = sym;
                    } else {
                        if k == "flashType" || k == "flash-type" {
                            diags.push(Diag::warn(format!(
                                "{}::{}: [Embed] `{k}` is deprecated, use advancedAntiAliasing",
                                class.name, v.name
                            )));
                        }
                        embed_map.push((k.clone(), val.clone()));
                    }
                }
                for val in &meta.positional {
                    let (s, sym) = emit::split_symbol(val);
                    if source.is_none() {
                        source = Some(s);
                        symbol = sym;
                    }
                }
                let Some(src) = source else {
                    // No `source`: the reference still records the class
                    // name and initializer, but `EmbedUtil.transcode`
                    // returns no asset and no source-level error follows
                    // (`skinClass`/`systemFont`/`fontFamily`-only embeds,
                    // e.g. CSS `local()` font faces).
                    if apply_source_less_initializer(v, &embed_map, &asset_short) {
                        continue;
                    }
                    diags.push(Diag::error(format!(
                        "{}::{}: unable to transcode [Embed] with no source",
                        class.name, v.name
                    )));
                    continue;
                };
                let kind = DefineKind::from_source(&src);
                // Rebuild ordered map with the resolved source first.
                let mut ordered = vec![("source".to_string(), src.clone())];
                if let Some(sym) = &symbol {
                    ordered.push(("symbol".to_string(), sym.clone()));
                }
                ordered.extend(embed_map);
                let base = kind.generated_base();
                let code = emit::emit_embed_class(&pkg, &asset_short, base, &ordered, &[]);
                self.generated.push((qualified.clone(), code));
                self.assets.push(EmbedAsset {
                    asset_class: qualified.clone(),
                    package: pkg.clone(),
                    source: src,
                    symbol,
                    kind,
                    embed_map: ordered,
                });
                // `generateClassInitializer` / `generateStringInitializer`.
                if v.ty == "Class" {
                    v.initializer = Some(asset_short);
                } else if v.ty == "String" {
                    v.initializer = Some(format!("\"{asset_short}\""));
                } else {
                    diags.push(Diag::error(format!(
                        "{}::{}: [Embed] requires :Class or :String, found :{}",
                        class.name, v.name, v.ty
                    )));
                }
            }
        }
        diags
    }
    fn generate(
        &mut self,
        program: &mut Program,
        _types: &HashMap<String, ClassInfo>,
    ) -> Vec<Diag> {
        // `EmbedExtension.generate`: per-asset DefineTag/subclass check.
        // The mini AST carries no `DefineTag`s, so unknown source kinds
        // (untranscodable) are errors here; resolved assets record their
        // synthetic classes for downstream link checks.
        let mut diags = vec![];
        for asset in &self.assets {
            if asset.kind == DefineKind::Unknown {
                diags.push(Diag::error(format!("unable to transcode {}", asset.source)));
            }
            let base = program
                .classes
                .iter()
                .find(|c| {
                    format!(
                        "{}{}",
                        if c.package.is_empty() {
                            String::new()
                        } else {
                            format!("{}.", c.package)
                        },
                        c.name
                    ) == asset.asset_class
                })
                .and_then(|c| c.super_class.as_deref());
            if let Err(need) = check_compat(asset.kind, base) {
                diags.push(Diag::warn(format!(
                    "asset class {} incompatible: {need}",
                    asset.asset_class
                )));
            }
        }
        // Materialize synthetic asset classes so later passes (and the
        // linker inventory) see them.
        for asset in &self.assets {
            let (short, pkg) = match asset.asset_class.rfind('.') {
                Some(i) => (
                    asset.asset_class[i + 1..].to_string(),
                    asset.asset_class[..i].to_string(),
                ),
                None => (asset.asset_class.clone(), String::new()),
            };
            if program
                .classes
                .iter()
                .any(|c| c.name == short && c.package == pkg)
            {
                continue;
            }
            program.classes.push(crate::ast::ClassDef {
                name: short.clone(),
                package: pkg,
                super_class: Some(asset.kind.generated_base().to_string()),
                attrs: vec!["public".to_string()],
                metadata: vec![crate::ast::Metadata::plain("ExcludeClass")],
                interfaces: vec![],
                imports: vec![asset.kind.generated_base().to_string()],
                members: vec![Member::Method(MethodDef {
                    name: "ctor".into(),
                    body_summary: "super();".into(),
                    is_static: false,
                    generated: true,
                    decl: crate::codegen::embed_ctor(&short),
                })],
                bindings: vec![],
            });
        }
        diags
    }
}

/// `[Embed]` member without a `source` (only `skinClass` / `systemFont` /
/// `fontFamily`): the reference still sets the var initializer to the
/// would-be asset class name (`generateClassInitializer`) but creates no
/// asset and logs nothing, because `EmbedEvaluator.generateSources` only
/// errors for params that carry a `source`. Returns `true` when the var was
/// handled (the caller skips the error).
fn apply_source_less_initializer(
    var: &mut VarDef,
    embed_map: &[(String, String)],
    asset_short: &str,
) -> bool {
    let source_less = embed_map
        .iter()
        .any(|(k, _)| matches!(k.as_str(), "skinClass" | "systemFont" | "fontFamily"));
    if !source_less {
        return false;
    }
    if var.ty == "Class" {
        var.initializer = Some(asset_short.to_string());
    } else if var.ty == "String" {
        var.initializer = Some(format!("\"{asset_short}\""));
    }
    true
}
