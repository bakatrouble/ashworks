//! Embed compatibility check (split from `embed`).

use super::DefineKind;

/// Short (unqualified) class name of a dotted or colon-form name.
fn short_name(name: &str) -> &str {
    name.rsplit(['.', ':']).next().unwrap_or(name)
}

/// Whether `base` names a class that is, or derives from, the
/// required player base for `kind`. Java's check is `isSubclassOf`
/// over the resolved hierarchy (`EmbedExtension.java:118-153`), so
/// the framework `*Asset` bases (`mx.core.ByteArrayAsset` and kin,
/// themselves subclasses of the player bases) satisfy it too.
/// Accepts dotted, colon-form, and imported short spellings.
fn base_satisfies(kind: DefineKind, base: &str) -> bool {
    let short = short_name(base);
    let player: &[&str] = match kind {
        DefineKind::Sprite => &["Sprite", "MovieClip"],
        DefineKind::Bits => &["Bitmap", "BitmapData"],
        DefineKind::Sound => &["Sound"],
        DefineKind::Font => &["Font"],
        DefineKind::Text => &["StaticText"],
        DefineKind::EditText => &["TextField"],
        DefineKind::Shape => &["Shape"],
        DefineKind::Button => &["SimpleButton"],
        DefineKind::BinaryData => &["ByteArray"],
        DefineKind::Unknown => return true,
    };
    if player.contains(&short) {
        return true;
    }
    // Framework asset bases (`DefineKind::generated_base` picks).
    let asset: &[&str] = match kind {
        DefineKind::Sprite => &[
            "SpriteAsset",
            "MovieClipLoaderAsset",
            "FlexSprite",
            "FlexMovieClip",
        ],
        DefineKind::Bits => &["BitmapAsset"],
        DefineKind::Sound => &["SoundAsset"],
        DefineKind::Font => &["FontAsset"],
        DefineKind::BinaryData => &["ByteArrayAsset"],
        DefineKind::Text | DefineKind::EditText | DefineKind::Shape | DefineKind::Button => {
            &["SpriteAsset"]
        }
        DefineKind::Unknown => return true,
    };
    asset.contains(&short)
}

/// Compat check behind `EmbedExtension.generate`'s tag chain;
/// `actual_base` in colon form, `None` passes (Java skips unresolved).
pub fn check_compat(kind: DefineKind, actual_base: Option<&str>) -> Result<(), String> {
    let Some(base) = actual_base else {
        return Ok(());
    };
    if base_satisfies(kind, base) {
        Ok(())
    } else {
        Err(format!("requires {}", kind.required_base()))
    }
}

/// Compat check over a superclass chain (direct base first):
/// passes when no chain is known (Java skips unresolved classes)
/// or when any link satisfies `kind` (`isSubclassOf`).
pub fn check_compat_chain(kind: DefineKind, chain: &[String]) -> Result<(), String> {
    if chain.iter().any(|base| base_satisfies(kind, base)) || chain.is_empty() {
        Ok(())
    } else {
        Err(format!("requires {}", kind.required_base()))
    }
}

/// The superclass chain of `asset_class` within `classes` (direct
/// base first, cycle-capped), following in-program links by short
/// or qualified name; empty when the class is not in the program.
pub fn superclass_chain(classes: &[crate::ast::ClassDef], asset_class: &str) -> Vec<String> {
    let mut chain = Vec::new();
    let mut current = classes.iter().find(|c| {
        let full = if c.package.is_empty() {
            c.name.clone()
        } else {
            format!("{}.{}", c.package, c.name)
        };
        full == asset_class || c.name == asset_class
    });
    for _ in 0..64 {
        let Some(class) = current else { break };
        let Some(base) = &class.super_class else {
            break;
        };
        chain.push(base.clone());
        current = classes.iter().find(|c| {
            let full = if c.package.is_empty() {
                c.name.clone()
            } else {
                format!("{}.{}", c.package, c.name)
            };
            full == *base || c.name == short_name(base)
        });
        if current.is_some_and(|c| chain.iter().any(|seen| seen == &c.name)) {
            break;
        }
    }
    chain
}
