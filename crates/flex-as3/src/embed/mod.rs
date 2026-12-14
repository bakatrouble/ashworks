//! Embed pass — `[Embed]` transcoding + asset-class synthesis
//! (Java: `EmbedExtension` + `EmbedEvaluator` + `EmbedClass.vm`).
//! Behavior: parse1 collects class-level refs; parse2 resolves one
//! asset per `[Embed]` var (`<Ref>_<var>`, `_embed_css_` → `_class<var>`);
//! generate validates assets. Transcoding lives in `flex-media`; the
//! `isPublic` check needs access flags the mini AST does not model.

use crate::ast::{Member, MethodDef, Program};
use crate::passes::{ClassInfo, Diag, Extension, Slot};
use std::collections::HashMap;

mod emit;
mod skin;

/// SWF tag family an embedded source maps to.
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
    /// Dispatch by file extension (`EmbedUtil.transcode` subset).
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

    /// Dispatch by explicit `mimeType` (wins over extension, like
    /// `EmbedUtil.transcode`); `None` falls back to [`Self::from_source`].
    #[must_use]
    pub fn from_mime(mime: &str) -> Option<Self> {
        let kind = match mime.to_ascii_lowercase().as_str() {
            "application/x-font-truetype"
            | "application/x-font-opentype"
            | "application/x-font-ttc"
            | "application/x-dfont"
            | "application/x-font" => Self::Font,
            "image/jpeg" | "image/jpg" | "image/png" | "image/gif" => Self::Bits,
            "audio/mpeg" => Self::Sound,
            "image/svg" | "image/svg-xml" => Self::Shape,
            "application/x-shockwave-flash" => Self::Sprite,
            "text/xml" | "application/octet-stream" | "application/x-pbj" => Self::BinaryData,
            _ => return None,
        };
        Some(kind)
    }

    /// Required superclass (`EmbedExtension.generate` checks).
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

    /// Default `extends` base (the framework `*Asset` pick).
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

/// Compat check behind `EmbedExtension.generate`'s tag chain;
/// `actual_base` in colon form, `None` passes (Java skips unresolved).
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

/// One resolved embed.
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
    /// CSS-carrier embed: the declaring var is a generated
    /// `_embed_css_…` var (Java `AtEmbed`/styles naming), so the
    /// asset class is the `_class_embed_css_…` carrier.
    pub css_embed: bool,
    /// `@font-face` embed: the declaring var is a generated
    /// `_embed__font_…` var (Java `StyleModule.java:846` naming).
    pub font_embed: bool,
}

/// Java `EmbedExtension` (+`EmbedEvaluator`, `EmbedSkinClassEvaluator`).
pub struct EmbedExtension {
    /// Resolved assets, in discovery order.
    pub assets: Vec<EmbedAsset>,
    /// Generated asset sources, in order.
    pub generated: Vec<(String, String)>,
    /// `unit.expressions` deps (`NameFormatter.toColon` asset names).
    pub type_deps: Vec<String>,
    /// Class-level `[Embed]` refs (parse1).
    pub class_embeds: Vec<String>,
    /// `[Embed(skinClass)]` inheritance deps (Java `EmbedSkinClassEvaluator`).
    pub skin_classes: Vec<String>,
}

impl EmbedExtension {
    #[must_use]
    pub fn new() -> Self {
        Self {
            assets: vec![],
            generated: vec![],
            type_deps: vec![],
            class_embeds: vec![],
            skin_classes: vec![],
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
        // Java `EmbedSkinClassEvaluator`: skinClass feeds inheritance deps.
        skin::collect(program, &mut self.class_embeds, &mut self.skin_classes);
        vec![]
    }
    // Flat parse2 walk mirrors `EmbedExtension.parse2`: allow the
    // line/complexity budgets here rather than splitting one branch
    // per metadata shape across helpers.
    #[allow(clippy::too_many_lines, reason = "flat parse2 walk, see above")]
    #[allow(clippy::cognitive_complexity, reason = "flat parse2 walk, see above")]
    fn parse2(&mut self, program: &mut Program, types: &HashMap<String, ClassInfo>) -> Vec<Diag> {
        let mut diags = vec![];
        let chains = skin::class_chains(program);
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
                // `_embed_css_` vars share the `_class` name.
                let css_embed = v.name.starts_with("_embed_css_");
                let font_embed = v.name.starts_with("_embed__font_");
                let asset_short = if css_embed {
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
                    // `_resolvedSource` is `source` for nested embeds.
                    if k == "source" || k == "_resolvedSource" {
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
                    // `systemFont`: the driver resolves the installed face
                    // to a file (`JREFontManager`) and stages it like `source=`.
                    if embed_map.iter().any(|(k, _)| k == "systemFont") {
                        let (code, asset) =
                            emit::system_font_asset(&pkg, &qualified, &asset_short, &embed_map);
                        self.generated.push((qualified.clone(), code));
                        self.assets.push(asset);
                        if v.ty == "Class" {
                            v.initializer = Some(asset_short);
                        } else if v.ty == "String" {
                            v.initializer = Some(format!("\"{asset_short}\""));
                        }
                        continue;
                    }
                    // `SkinTranscoder.java:66-77`: stage the generated skin subclass.
                    if let Some((_, skin)) = embed_map.iter().find(|(k, _)| k == "skinClass") {
                        let code = skin::generate(&pkg, &asset_short, skin, &chains, types);
                        self.generated.push((qualified.clone(), code));
                    }
                    // Sourceless embeds still set the initializer, no asset.
                    if emit::apply_source_less_initializer(v, &embed_map, &asset_short) {
                        continue;
                    }
                    diags.push(Diag::error(format!(
                        "{}::{}: unable to transcode [Embed] with no source",
                        class.name, v.name
                    )));
                    continue;
                };
                let mime_arg = embed_map
                    .iter()
                    .find(|(k, _)| k == "mimeType")
                    .map(|(_, v)| v.as_str());
                let kind = mime_arg
                    .and_then(DefineKind::from_mime)
                    .unwrap_or_else(|| DefineKind::from_source(&src));
                // Rebuild ordered map with the resolved source first.
                let mut ordered = vec![("source".to_string(), src.clone())];
                if let Some(sym) = &symbol {
                    ordered.push(("symbol".to_string(), sym.clone()));
                }
                ordered.extend(embed_map);
                let base = kind.generated_base();
                // `PBJTranscoder`: Shader + ByteArray subclass units.
                let is_pbj = ordered
                    .iter()
                    .find(|(k, _)| k == "mimeType")
                    .is_some_and(|(_, v)| v.eq_ignore_ascii_case("application/x-pbj"))
                    || (ordered.iter().all(|(k, _)| k != "mimeType")
                        && src
                            .rsplit('.')
                            .next()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("pbj")));
                if is_pbj {
                    self.generated.extend(emit::pbj_generated_sources(
                        &pkg,
                        &qualified,
                        &asset_short,
                        base,
                        &ordered,
                    ));
                    // PBJ additionalAssets sibling dep (ByteArray).
                    self.type_deps
                        .push(emit::to_colon(&format!("{qualified}ByteArray")));
                } else {
                    let code = emit::emit_embed_class(&pkg, &asset_short, base, &ordered, &[]);
                    self.generated.push((qualified.clone(), code));
                }
                self.assets.push(EmbedAsset {
                    asset_class: qualified.clone(),
                    package: pkg.clone(),
                    source: src,
                    symbol,
                    kind,
                    embed_map: ordered,
                    css_embed,
                    font_embed,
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
        // `EmbedExtension.generate` checks.
        let mut diags = vec![];
        for asset in &self.assets {
            if asset.kind == DefineKind::Unknown {
                diags.push(Diag::error(format!("unable to transcode {}", asset.source)));
            }
            let base = program
                .classes
                .iter()
                .find(|c| {
                    let full = if c.package.is_empty() {
                        c.name.clone()
                    } else {
                        format!("{}.{}", c.package, c.name)
                    };
                    full == asset.asset_class
                })
                .and_then(|c| c.super_class.as_deref());
            if let Err(need) = check_compat(asset.kind, base) {
                diags.push(Diag::warn(format!(
                    "asset class {} incompatible: {need}",
                    asset.asset_class
                )));
            }
        }
        // Materialize synthetic classes for later passes.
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
