//! StyleDef IR: subjects, declarations, embeds, imports.

/// `StyleDef.createTypeName`: make a subject safe for an ActionScript class
/// name.
#[must_use]
pub fn create_type_name(subject: &str) -> String {
    subject.replace('.', "_")
}

/// `StyleDef.dehyphenize`: `font-size` → `fontSize`.
#[must_use]
pub fn dehyphenize(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut upper = false;
    for char in name.chars() {
        if upper {
            out.extend(char.to_uppercase());
            upper = false;
        } else if char == '-' {
            upper = true;
        } else {
            out.push(char);
        }
    }
    out
}

/// `MediaList.toEscapedString`: comma-joined queries with `"` escaped for
/// ActionScript source.
#[must_use]
pub fn escape_media_list(queries: &[String]) -> String {
    queries.join(", ").replace('"', "\\\"")
}

// ---------------------------------------------------------------------------
// IR
// ---------------------------------------------------------------------------

/// One dehyphenized `name: value;` property (`StyleProperty` parity).
#[derive(Clone, Debug)]
pub struct StylePropIr {
    pub name: String,
    pub value: String,
    pub line: u32,
}

/// One link in a selector ancestor chain (`StyleSelector` parity).
#[derive(Clone, Debug)]
pub struct SelectorNodeIr {
    /// Type name, `""` for class-only selectors, `"*"` for the bare universal.
    pub value: String,
    /// `(kind, value)` with kind `class` / `id` / `pseudo`.
    pub conditions: Vec<(String, String)>,
}

/// One `StyleDeclarationBlock`: properties sharing a media list.
#[derive(Clone, Debug, Default)]
pub struct DeclBlockIr {
    /// `None` for unconditional blocks, else the escaped media query string.
    pub media: Option<String>,
    pub props: Vec<StylePropIr>,
    pub effects: Vec<String>,
}

/// One Flex 4 style declaration: a single selector with its blocks.
#[derive(Clone, Debug)]
pub struct AdvancedDeclIr {
    pub selector_text: String,
    pub chain: Vec<SelectorNodeIr>,
    pub blocks: Vec<DeclBlockIr>,
}

impl AdvancedDeclIr {
    pub(crate) fn has_effect_styles(&self) -> bool {
        self.blocks.iter().any(|block| !block.effects.is_empty())
    }
}

/// One `[Embed(…)]` (`AtEmbed` parity).
#[derive(Clone, Debug)]
pub struct EmbedIr {
    pub prop_name: String,
    pub attrs: Vec<(String, String)>,
    /// `true` → `String` type, `false` → `Class` type.
    pub is_string: bool,
    pub line: u32,
}

impl EmbedIr {
    pub(crate) fn ty(&self) -> &'static str {
        if self.is_string { "String" } else { "Class" }
    }
}

/// One `@import` from a `ClassReference("…")` value.
#[derive(Clone, Debug)]
pub struct ImportIr {
    pub path: String,
    pub line: u32,
}

/// One subject bucket: the `StyleDef` equivalent.
#[derive(Clone, Debug)]
pub struct StyleDefIr {
    /// First-seen rightmost selector value (`"*"` for the universal
    /// bucket, `"global"` only when a `global` selector created it —
    /// Java `StyleDef.subject`, `StyleModule.java:535-560`).
    pub subject: String,
    /// Flex 3 only: whether the subject came from a type selector.
    pub is_type_selector: bool,
    pub advanced: bool,
    /// Flex 4: one entry per distinct selector.
    pub declarations: Vec<AdvancedDeclIr>,
    /// Flex 3: merged properties across the whole bucket (later wins).
    pub styles: Vec<StylePropIr>,
    /// Flex 3: `*Effect` property names in first-seen order.
    pub effect_styles: Vec<String>,
}

/// Properties in Java `HashMap` iteration order over their names
/// (`StyleDeclarationBlock.properties`, `StyleDeclarationBlock.java:60-65`;
/// `StyleDef.styles`, `StyleDef.java:92`): the Velocity templates
/// iterate the map values, so emission order is bucket order over
/// first-put order (duplicates cannot occur: puts overwrite in place).
#[must_use]
pub fn hashmap_ordered_props(props: &[StylePropIr]) -> Vec<&StylePropIr> {
    let names: Vec<String> = props.iter().map(|prop| prop.name.clone()).collect();
    crate::java_hash::hashmap_iteration_order(&names)
        .into_iter()
        .map(|index| &props[index])
        .collect()
}

impl StyleDefIr {
    /// `StyleDef.getTypeName`: `*` → `global`, else [`create_type_name`].
    #[must_use]
    pub fn type_name(&self) -> String {
        if self.subject == "*" {
            "global".to_string()
        } else {
            create_type_name(&self.subject)
        }
    }
}
