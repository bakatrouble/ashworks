//! Embed compatibility check (split from `embed`).

use super::DefineKind;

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
