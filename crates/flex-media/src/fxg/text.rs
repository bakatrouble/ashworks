#![allow(
    clippy::format_push_string,
    clippy::cast_possible_truncation,
    reason = "direct port of Java StringBuilder appends; Java Random nextInt truncation is contractual"
)]
//! FXG text wrapper generation (`FlexFXG2SWFTranscoder.flexText`
//! port): one generated `SpriteVisualElement` subclass per
//! `RichText`/`TextGraphic` element, building the ATE tree in
//! `createText()`; the SWF side keeps an empty frameless sprite
//! for the element (see `emit::emit_node`).
//!
//! Pinned from reference keep-generated output (Java
//! `flex2.compiler.fxg.FlexFXG2SWFTranscoder`, decompiled):
//! - The `_Text<digits>` class suffix is **not a hash**:
//!   `createUniqueName(className + "_Text")` appends
//!   `java.util.Random.nextInt()` from a static unseeded
//!   `new Random()` (`flex2/compiler/fxg/FlexFXG2SWFTranscoder.java:661,663`),
//!   so reference runs disagree with each other. Negative
//!   values render with `_` for `-` (`_Text_123`), positive ones
//!   concatenate directly (`_Text123`). Link-report canonicalization
//!   masks these names.
//! - Attribute emission order is `java.util.HashMap(4)` bucket
//!   order over document-order insertions (see
//!   `crate::java_hash::hashmap_iteration_order_sized`), filtered
//!   by Type property/style classification (see `super::textgen`).
//! - Wrapper assembly strings are byte-ported from the Java
//!   builder, including its mixed `\n` header and `\r\n` body.
//!
//! Contained gates (generation returns no wrapper for the
//! element): `img` embed class vars, `link*Format` properties,
//! blend/filter/mask ("advanced graphics") on the text root,
//! and unknown/nested content elements. The ASC/linker plumbing
//! that compiles wrapper sources and registers their sprites is
//! outside this module (see `FxgTextWrapper` consumers).

use super::textgen::generate_rich_text_body;
use std::time::{SystemTime, UNIX_EPOCH};

/// Java advanced-graphics symbol-class family
/// (`FlexFXG2SWFTranscoder.advancedGraphics`, `:368-452`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvancedKind {
    /// `<class>_Maskee<draw>`: the masked node's sprite (`:382-386`).
    Maskee,
    /// `<class>_Mask<draw>`: a luminosity mask sprite (`:243-283`).
    Mask,
    /// PixelBender blend shader class (`<class><draw>`, extends Shape,
    /// `this.blendShader = new HueShader()`), advancedGraphics
    /// `:311-315`, generateBlendModeImport/Shader `:457-493`.
    Blend,
}

/// One generated text wrapper class: simple class name
/// (`x14_Text1519164894`-shaped), qualified name, generated
/// unit name, and AS3 source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FxgTextWrapper {
    pub class_name: String,
    pub qualified_name: String,
    /// Generated unit (source-file) name: the qualified name
    /// with package dots as path separators plus `.as`
    /// (`fxg/views/x14_Text<HASH>.as`, the reference unit
    /// naming in link reports).
    pub unit_name: String,
    pub source: String,
}

/// Owned text-preserving FXG tree for wrapper generation (the
/// emit tree drops text events; see `super::tree`).
#[derive(Debug, Clone)]
pub(crate) struct TextTree {
    pub(crate) name: String,
    pub(crate) attrs: Vec<(String, String)>,
    pub(crate) children: Vec<TextChild>,
}

#[derive(Debug, Clone)]
pub(crate) enum TextChild {
    Elem(TextTree),
    Text(String),
}

/// Generate wrappers for every `RichText`/`TextGraphic` element
/// in the main graphic (document order; `Library`/`Definition`
/// subtrees excluded). Suffixes come from a time-seeded Java
/// `Random` port, matching the reference's nondeterminism.
#[must_use]
pub fn fxg_text_wrappers(bytes: &[u8], package: &str, class_name: &str) -> Vec<FxgTextWrapper> {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(0))
        ^ u64::from(std::process::id()) << 32;
    fxg_text_wrappers_with_seed(bytes, package, class_name, seed)
}

/// [`fxg_text_wrappers`] with an explicit `java.util.Random`
/// seed (deterministic generation for tests).
#[must_use]
pub fn fxg_text_wrappers_with_seed(
    bytes: &[u8],
    package: &str,
    class_name: &str,
    seed: u64,
) -> Vec<FxgTextWrapper> {
    let Ok(root) = parse_text_tree(bytes) else {
        return Vec::new();
    };
    let mut roots: Vec<&TextTree> = Vec::new();
    collect_text_roots(&root, &mut roots);
    let mut rng = JavaRandom::new(seed);
    let mut out = Vec::new();
    for node in roots {
        let simple = create_unique_name(&format!("{class_name}_Text"), &mut rng);
        let Some(source) = generate_wrapper(node, package, &simple) else {
            continue;
        };
        let qualified = if package.is_empty() {
            simple.clone()
        } else {
            format!("{package}.{simple}")
        };
        let unit_name = format!("{}.as", qualified.replace('.', "/"));
        out.push(FxgTextWrapper {
            class_name: simple,
            qualified_name: qualified,
            unit_name,
            source,
        });
    }
    out
}

fn collect_text_roots<'a>(node: &'a TextTree, out: &mut Vec<&'a TextTree>) {
    match node.name.as_str() {
        "Library" | "Definition" | "Private" | "metadata" => {}
        "RichText" | "TextGraphic" => out.push(node),
        _ => {
            for child in &node.children {
                if let TextChild::Elem(child_node) = child {
                    collect_text_roots(child_node, out);
                }
            }
        }
    }
}

/// Java `flexText` wrapper assembly. `None` gates: advanced
/// graphics on the root (blendMode attr, `filters`/`mask`
/// children), or a contained generation gate in the body.
fn generate_wrapper(node: &TextTree, package: &str, class_name: &str) -> Option<String> {
    // Java `flexText` only shells to advanced graphics for PixelBender
    // blends (`hasAdvancedGraphics`, FlexFXG2SWFTranscoder.java:350-366);
    // ordinary blend modes ride the text sprite's PO3 placement instead
    // and keep the generated wrapper unchanged.
    if super::blend::is_pixel_bender(
        node.attrs
            .iter()
            .find(|(k, _)| k == "blendMode")
            .map(|(_, v)| v.as_str()),
    ) {
        return None;
    }
    if node.children.iter().any(|c| match c {
        TextChild::Elem(e) => matches!(e.name.as_str(), "filters" | "mask"),
        TextChild::Text(_) => false,
    }) {
        return None;
    }
    let body = generate_rich_text_body(node)?;
    let mut buf = String::with_capacity(4096);
    buf.push_str(&format!("package {package}\n"));
    buf.push_str("{\n\n");
    buf.push_str("import flash.events.Event;\n");
    buf.push_str("import flashx.textLayout.elements.*;\n");
    buf.push_str("import flashx.textLayout.formats.TextLayoutFormat;\n");
    buf.push_str("import mx.core.IFlexModuleFactory;\n");
    buf.push_str("import mx.core.mx_internal;\n");
    buf.push_str("import spark.components.RichText;\n");
    buf.push_str("import spark.core.SpriteVisualElement;\n\n");
    buf.push_str("use namespace mx_internal;\n\n");
    buf.push_str(&format!(
        "public class {class_name} extends SpriteVisualElement\n"
    ));
    buf.push_str("{\n");
    buf.push_str(&format!("    public function {class_name}()\n"));
    buf.push_str("    {\n");
    buf.push_str("        super();\n");
    buf.push_str("        this.nestedSpriteVisualElement = true;\n");
    buf.push_str("        createText();\n");
    buf.push_str("    }\n");
    buf.push('\n');
    buf.push_str("    private var _richTextComponent:RichText;\n\n");
    buf.push_str("    private function createText():void\n");
    buf.push_str("    {\n");
    buf.push_str(&body);
    buf.push_str("    }\n");
    buf.push_str(&module_factory_override());
    buf.push_str("}\n");
    buf.push_str("}\n");
    Some(buf)
}

fn module_factory_override() -> String {
    [
        "\r\n    /**\r\n",
        "     *  @private\r\n",
        "     *  Create a module factory override so we do not try to use a RichText's\r\n",
        "     *  styles until we have a module factory. The module factory will tell us\r\n",
        "     *  which style manager to use.\r\n",
        "     */\r\n",
        "    override public function set moduleFactory(factory:IFlexModuleFactory):void\r\n",
        "    {\r\n",
        "        super.moduleFactory = factory;\r\n",
        "        _richTextComponent.regenerateStyleCache(true);\r\n",
        "        _richTextComponent.styleChanged(null);\r\n",
        "        _richTextComponent.stylesInitialized();\r\n",
        "        _richTextComponent.validateProperties();\r\n",
        "        _richTextComponent.validateSize();\r\n",
        "        _richTextComponent.setLayoutBoundsSize(NaN, NaN);\r\n",
        "        _richTextComponent.validateDisplayList();\r\n",
        "        invalidateSize();\r\n",
        "    }\r\n",
    ]
    .concat()
}

/// Java `StringUtils.formatString`: quoted AS string literal with
/// `\\b \\t \\n \\f \\r \\" \\\\` escapes (a backslash before `u`
/// stays single) and the `\\x<decimal>X` quirk for other controls.
pub(crate) fn format_string(content: &str) -> String {
    let mut out = String::with_capacity(content.len() + 2);
    out.push('"');
    let bytes: Vec<char> = content.chars().collect();
    for (i, ch) in bytes.iter().enumerate() {
        match ch {
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            '"' => out.push_str("\\\""),
            '\\' => {
                if bytes.get(i + 1) == Some(&'u') {
                    out.push('\\');
                } else {
                    out.push_str("\\\\");
                }
            }
            c if (*c as u32) < 0x20 => {
                out.push_str("\\x");
                out.push_str(&(*c as u32).to_string());
                out.push('X');
            }
            c => out.push(*c),
        }
    }
    out.push('"');
    out
}

/// `java.util.Random.nextInt()` (48-bit LCG): the Java text-class
/// suffix source (`new Random()` — time-seeded, so reference
/// suffixes differ run to run; see `super::text`).
#[derive(Debug, Clone)]
pub(crate) struct JavaRandom {
    seed: u64,
}

impl JavaRandom {
    pub(crate) fn new(seed: u64) -> Self {
        Self {
            seed: (seed ^ 0x0005_DEEC_E66D) & ((1u64 << 48) - 1),
        }
    }

    pub(crate) fn next_int(&mut self) -> i32 {
        self.seed =
            (self.seed.wrapping_mul(0x0005_DEEC_E66D).wrapping_add(11)) & ((1u64 << 48) - 1);
        (self.seed >> 16) as i32
    }
}

/// Java `createUniqueName`: `base + Random.nextInt()` with any
/// `-` in the suffix replaced by `_` (negative values gain a `_`).
pub(crate) fn create_unique_name(base: &str, rng: &mut JavaRandom) -> String {
    let suffix = rng.next_int().to_string().replace('-', "_");
    format!("{base}{suffix}")
}

fn local_name(raw: &str) -> &str {
    raw.rsplit(':').next().unwrap_or(raw)
}

fn parse_text_tree(bytes: &[u8]) -> Result<TextTree, String> {
    use quick_xml::Reader;
    use quick_xml::events::Event;
    let text = std::str::from_utf8(bytes).map_err(|e| format!("fxg must be UTF-8: {e}"))?;
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut stack: Vec<TextTree> = Vec::new();
    let mut root: Option<TextTree> = None;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                stack.push(TextTree {
                    name: local_name(e.name().as_ref()).to_string(),
                    attrs: element_attrs(&e)?,
                    children: Vec::new(),
                });
            }
            Ok(Event::Empty(e)) => {
                let node = TextTree {
                    name: local_name(e.name().as_ref()).to_string(),
                    attrs: element_attrs(&e)?,
                    children: Vec::new(),
                };
                push_node(&mut stack, &mut root, node)?;
            }
            Ok(Event::End(_)) => {
                let node = stack.pop().ok_or_else(|| "unbalanced FXG".to_string())?;
                push_node(&mut stack, &mut root, node)?;
            }
            Ok(Event::Text(e)) => {
                let decoded = quick_xml::escape::unescape(e.as_ref())
                    .map_err(|err| format!("fxg text escape: {err}"))?
                    .into_owned();
                push_text(&mut stack, decoded);
            }
            Ok(Event::CData(e)) => {
                push_text(&mut stack, e.as_ref().to_string());
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(format!("fxg xml: {e}")),
        }
        buf.clear();
    }
    if !stack.is_empty() {
        return Err("unclosed FXG elements".to_string());
    }
    root.ok_or_else(|| "empty FXG document".to_string())
}

fn push_node(
    stack: &mut [TextTree],
    root: &mut Option<TextTree>,
    node: TextTree,
) -> Result<(), String> {
    if let Some(top) = stack.last_mut() {
        top.children.push(TextChild::Elem(node));
        Ok(())
    } else if root.is_none() {
        *root = Some(node);
        Ok(())
    } else {
        Err("multiple FXG roots".to_string())
    }
}

fn push_text(stack: &mut [TextTree], text: String) {
    if let Some(top) = stack.last_mut() {
        match top.children.last_mut() {
            Some(TextChild::Text(prev)) => prev.push_str(&text),
            _ => top.children.push(TextChild::Text(text)),
        }
    }
}

fn element_attrs(e: &quick_xml::events::BytesStart<'_>) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for a in e.attributes() {
        let a = a.map_err(|e| format!("fxg attr: {e}"))?;
        let key = local_name(a.key.as_ref()).to_string();
        if key == "xmlns" || key.starts_with("xmlns:") {
            continue;
        }
        let raw = a.value.into_owned();
        let value = quick_xml::escape::unescape(&raw)
            .map_err(|e| format!("fxg attr escape: {e}"))?
            .into_owned();
        out.push((key, value));
    }
    Ok(out)
}
