//! `fx:Style` declaration name conversion
//! (`flex2.compiler.css.StyleDef.dehyphenize` parity for inline
//! style blocks and `@font-face` descriptors). Declaration values
//! render through the shared `flex-css` pipeline
//! (`build_style_defs`), mirroring `Descriptor.getValueAsString`.

/// `background-color` → `backgroundColor` (`CssCompiler` dehyphenizes
/// property names before `StyleDef.vm` prints them).
pub(crate) fn dehyphenize(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut upper = false;
    for ch in name.chars() {
        if upper {
            out.extend(ch.to_uppercase());
            upper = false;
        } else if ch == '-' {
            upper = true;
        } else {
            out.push(ch);
        }
    }
    out
}
