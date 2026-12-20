//! Type-directed MXML text values: a faithful port of `TextParser`
//! (`modules/compiler/src/java/flex2/compiler/mxml/lang/TextParser.java`)
//! plus the `StringUtils` token scanners it builds on
//! (`modules/swfutils/src/java/flash/util/StringUtils.java`), split
//! into [`numbers`] (the `parseInt`/`parseNumber`/`parsePercentage`
//! family) and [`strings`] (the token scanners, `parseStringList`,
//! scoped names) under the crate's 400-line layout cap.

mod numbers;
mod strings;

pub(crate) use numbers::{
    java_double_to_string, parse_int, parse_number, parse_percentage, parse_uint,
};
pub(crate) use strings::control_trim;
use strings::unformat_string;
pub(crate) use strings::{
    analyze_scoped_name, cleanup_at_function_escapes, cleanup_binding_escapes, find_closing_token,
    find_nth_unescaped, is_array_text, is_empty_array_text, parse_boolean, parse_class_name,
    parse_reg_exp, parse_string,
};
pub use strings::{is_binding_expression, is_two_way_binding_expression, parse_string_list};

/// `TextParser` error codes (`TextParser.java:59-68`): the diagnostics
/// the typed dispatch reports through `TextValueParser.error`
/// (`AbstractBuilder.java:286-338`), with the catalog templates of
/// `compiler.mxml.builder.AbstractBuilder.*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextParseErrorKind {
    InvalidTextForType,
    InvalidPercentage,
    PercentagesNotAllowed,
    TypeNotSerializable,
}

/// One `TextParser.error(code, text, type, arrayElementType)` call
/// (`TextParser.java:174`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TextParseDiag {
    pub kind: TextParseErrorKind,
    pub text: String,
    pub type_name: String,
    pub array_suffix: String,
}

impl TextParseDiag {
    /// `AbstractBuilder.TextValueParser.error` message text
    /// (`AbstractBuilder.java:302-315`).
    pub(crate) fn message(&self, desc: &str) -> String {
        match self.kind {
            TextParseErrorKind::InvalidTextForType => format!(
                "Initializer for '{desc}': cannot parse value of type {}{} from text '{}'.",
                self.type_name, self.array_suffix, self.text
            ),
            TextParseErrorKind::InvalidPercentage => {
                format!(
                    "Initializer for '{desc}': invalid percentage expression: {}.",
                    self.text
                )
            }
            TextParseErrorKind::PercentagesNotAllowed => {
                format!("Initializer for '{desc}': percentages are not allowed here.")
            }
            TextParseErrorKind::TypeNotSerializable => format!(
                "Initializer for '{desc}': values of type {} cannot be represented in text.",
                self.type_name
            ),
        }
    }
}

fn invalid_text(text: &str, type_name: &str, element_type: &str) -> TextParseDiag {
    TextParseDiag {
        kind: TextParseErrorKind::InvalidTextForType,
        text: text.to_string(),
        type_name: type_name.to_string(),
        array_suffix: if type_name == "Array" {
            format!("[{element_type}]")
        } else {
            String::new()
        },
    }
}

/// Processing flags (`TextParser.java:70-79`) the port's callers set:
/// attribute paths set the color flag from `[Inspectable(format)]` /
/// `[Style(format)]` (`AbstractBuilder.java:367-372,647-649`) and the
/// percentage flag from `[PercentProxy]`
/// (`AbstractBuilder.java:371,528-551`); FXG documents add the ignore
/// flags (`AbstractBuilder.java:102-107`).
#[derive(Debug, Clone, Copy, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the TextParser flag bits (TextParser.java:70-79) one-to-one"
)]
pub(crate) struct TextFlags {
    pub convert_color_names: bool,
    pub allow_percentages: bool,
    pub ignore_array_syntax: bool,
    pub collapse_white_space: bool,
    /// FXG documents (`AbstractBuilder.java:102-107`): binding
    /// syntax is literal text there.
    pub fxg_document: bool,
    /// Set by `parse()` after `cleanupAtFunctionEscapes` runs
    /// (`TextParser.java:217-218`); array elements re-enter with
    /// flags `0` (`TextParser.java:589`), clearing it.
    pub(crate) ignore_at_function_escape: bool,
}

/// A parsed rvalue, mirroring the Java objects `parseValue` returns
/// (`TextParser.java:386-473`): `Integer`, `Long` (uint), `Double`,
/// `Boolean`, `String`, the rep `Array`, and the bare name texts the
/// `className`/`functionText`/`percentage` callbacks hand to
/// `ValueInitializer.formatExpr` (`ValueInitializer.java:1548-1643`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ParsedValue {
    Text(String),
    Boolean(bool),
    Int(i32),
    UInt(u32),
    Double(f64),
    Array(Vec<ParsedValue>),
    /// Class name / function text / RegExp literal, emitted bare.
    Bare(String),
    /// `percentage()` callback value (`AbstractBuilder.java:238-242`).
    Percentage(f64),
}

impl ParsedValue {
    fn number_text(&self) -> Option<String> {
        match self {
            Self::Int(n) => Some(n.to_string()),
            Self::UInt(n) => Some(n.to_string()),
            Self::Double(n) | Self::Percentage(n) => Some(java_double_to_string(*n)),
            _ => None,
        }
    }

    /// `ValueInitializer.formatExpr`
    /// (`ValueInitializer.java:1548-1643`, node form `:1513-1643`):
    /// the rvalue rendered for an lvalue of `target` type.
    /// `Array` rvalues render through `asArrayLiteral`
    /// (`ValueInitializer.java:1653-1675`) before the target dispatch.
    pub(crate) fn format_for(&self, target: &str) -> genco_lang_as3::Tokens {
        if let Self::Array(elements) = self {
            let mut tokens = super::super::genco_render::raw("[");
            for (i, element) in elements.iter().enumerate() {
                if i > 0 {
                    tokens.append(", ");
                }
                tokens.append(element.format_for("*"));
            }
            tokens.append("]");
            return tokens;
        }
        match target {
            "String" => match self {
                Self::Text(s) => quoted_string(s),
                _ => self.format_for("*"),
            },
            "Boolean" => match self {
                Self::Boolean(b) => super::super::genco_render::raw(&b.to_string()),
                _ => self.format_for("*"),
            },
            "Number" | "int" | "uint" => self.number_text().map_or_else(
                || self.format_for("*"),
                |n| super::super::genco_render::raw(&n),
            ),
            "Class" | "Function" | "RegExp" => match self {
                Self::Bare(s) => super::super::genco_render::raw(s),
                _ => self.format_for("*"),
            },
            _ => match self {
                Self::Text(s) => quoted_string(s),
                Self::Boolean(b) => super::super::genco_render::raw(&b.to_string()),
                Self::Bare(s) => super::super::genco_render::raw(s),
                _ => super::super::genco_render::raw(&self.number_text().unwrap_or_default()),
            },
        }
    }
}

/// `literalString(StringUtils.unformatString(value))`
/// (`ValueInitializer.java:1548-1551,1565`).
fn quoted_string(s: &str) -> genco_lang_as3::Tokens {
    super::super::genco_render::quoted(&unformat_string(s))
}

/// `TextParser.parseArray` (`TextParser.java:514-606`): bracketed,
/// quote-aware element split; a nested `[` outside quotes drops
/// (the Java `TODO nested arrays?`). `None` means "not array
/// syntax" (only when singleton coercion is off); `Some(Err)`
/// carries the element diagnostics (the Java element `error()`
/// calls before `parseArray` returns null).
fn parse_array_internal(
    text: &str,
    element_type: &str,
    coerce_singleton: bool,
    flags: TextFlags,
) -> Option<Result<Vec<ParsedValue>, Vec<TextParseDiag>>> {
    let trimmed = control_trim(text);
    if flags.ignore_array_syntax || !is_array_text(trimmed) {
        return if coerce_singleton {
            Some(parse_value(text, element_type, "*", flags).map(|element| vec![element]))
        } else {
            None
        };
    }
    if is_empty_array_text(trimmed) {
        return Some(Ok(Vec::new()));
    }
    let element_flags = TextFlags::default();
    let mut result: Vec<ParsedValue> = Vec::new();
    let mut buffer = String::new();
    let mut quote_char = '\'';
    let mut in_quotes = false;
    for c in trimmed.chars().skip(1) {
        match c {
            '[' => {
                if in_quotes {
                    buffer.push(c);
                }
            }
            '"' | '\'' => {
                if in_quotes {
                    if quote_char == c {
                        in_quotes = false;
                    } else {
                        buffer.push(c);
                    }
                } else {
                    in_quotes = true;
                    quote_char = c;
                }
            }
            ',' | ']' => {
                if in_quotes {
                    buffer.push(c);
                } else {
                    let element_text = control_trim(&buffer).to_string();
                    buffer.clear();
                    match parse_value(&element_text, element_type, "*", element_flags) {
                        Ok(element) => result.push(element),
                        Err(diags) => return Some(Err(diags)),
                    }
                }
            }
            _ => buffer.push(c),
        }
    }
    Some(Ok(result))
}

/// `TextParser.parseObject` (`TextParser.java:486-509`): Boolean,
/// then Array, then Number, else the raw text. The array attempt's
/// diagnostics drop with its null result exactly as in Java (with
/// the `*` element type this port passes, elements never fail).
fn parse_object(text: &str, element_type: &str, flags: TextFlags) -> ParsedValue {
    let temp = control_trim(text);
    if let Some(b) = parse_boolean(temp) {
        return ParsedValue::Boolean(b);
    }
    if let Some(Ok(elements)) = parse_array_internal(temp, element_type, false, flags) {
        return ParsedValue::Array(elements);
    }
    if let Some(number) = parse_number(temp, flags.convert_color_names) {
        return number;
    }
    ParsedValue::Text(text.to_string())
}

fn invalid(text: &str, type_name: &str, element_type: &str) -> Vec<TextParseDiag> {
    vec![invalid_text(text, type_name, element_type)]
}

/// `TextParser.parseValue` (`TextParser.java:386-473`): the
/// type-directed dispatch. `type_name` is the harvested dotted AS3
/// type (`SymbolTable` spellings: `String`, `int`, `*`, …) and
/// `element_type` the array element type (`TextValueParser`
/// object-type default, `AbstractBuilder.java:87-110`).
pub(crate) fn parse_value(
    text: &str,
    type_name: &str,
    element_type: &str,
    flags: TextFlags,
) -> Result<ParsedValue, Vec<TextParseDiag>> {
    match type_name {
        "*" | "Object" => Ok(parse_object(text, element_type, flags)),
        "String" => Ok(ParsedValue::Text(parse_string(text, flags))),
        "Number" | "int" | "uint" => {
            if text.contains('%') {
                if !flags.allow_percentages {
                    return Err(vec![TextParseDiag {
                        kind: TextParseErrorKind::PercentagesNotAllowed,
                        text: text.to_string(),
                        type_name: type_name.to_string(),
                        array_suffix: String::new(),
                    }]);
                }
                return match parse_percentage(text) {
                    Some(value) => Ok(ParsedValue::Percentage(value)),
                    None => Err(vec![TextParseDiag {
                        kind: TextParseErrorKind::InvalidPercentage,
                        text: text.to_string(),
                        type_name: type_name.to_string(),
                        array_suffix: String::new(),
                    }]),
                };
            }
            let parsed = match type_name {
                "int" => parse_int(text, flags.convert_color_names).map(ParsedValue::Int),
                "uint" => parse_uint(text, flags.convert_color_names).map(ParsedValue::UInt),
                _ => parse_number(text, flags.convert_color_names),
            };
            parsed.ok_or_else(|| invalid(text, type_name, element_type))
        }
        "Boolean" => parse_boolean(text)
            .map(ParsedValue::Boolean)
            .ok_or_else(|| invalid(text, type_name, element_type)),
        "RegExp" => parse_reg_exp(text)
            .map(ParsedValue::Bare)
            .ok_or_else(|| invalid(text, type_name, element_type)),
        "Array" => match parse_array_internal(text, element_type, true, flags) {
            Some(Ok(elements)) => Ok(ParsedValue::Array(elements)),
            Some(Err(mut diags)) => {
                diags.push(invalid_text(text, type_name, element_type));
                Err(diags)
            }
            None => Err(invalid(text, type_name, element_type)),
        },
        "Function" => Ok(ParsedValue::Bare(control_trim(text).to_string())),
        ty if super::accepts_class_ref(Some(ty)) => parse_class_name(text)
            .map(ParsedValue::Bare)
            .ok_or_else(|| invalid(text, type_name, element_type)),
        _ => Err(vec![TextParseDiag {
            kind: TextParseErrorKind::TypeNotSerializable,
            text: text.to_string(),
            type_name: type_name.to_string(),
            array_suffix: String::new(),
        }]),
    }
}

/// `TextParser.parse` (`TextParser.java:183-244`) into
/// `parseValue`, minus the phases the gen pipeline owns (binding
/// expressions and `@` functions are detected by callers first):
/// the binding/at-function escape cleanups run here
/// (`TextParser.java:197,217-218`), then the typed dispatch. FXG
/// documents (`AbstractBuilder.java:102-107`) skip the binding
/// cleanup and array syntax: `FlagIgnoreBinding` |
/// `FlagIgnoreArraySyntax` | `FlagIgnoreAtFunctionEscape` are
/// pre-set before `parse()` runs.
pub(crate) fn parse_typed_value(
    text: &str,
    type_name: &str,
    flags: TextFlags,
) -> Result<ParsedValue, Vec<TextParseDiag>> {
    let mut flags = flags;
    flags.ignore_at_function_escape = true;
    if flags.fxg_document {
        flags.ignore_array_syntax = true;
        let cleaned = cleanup_at_function_escapes(text);
        return parse_value(&cleaned, type_name, "*", flags);
    }
    let cleaned = cleanup_at_function_escapes(&cleanup_binding_escapes(text));
    parse_value(&cleaned, type_name, "*", flags)
}
