//! Declaration values: token collection and normalization into [`CssValue`]
//! (the `Descriptor.get*AsString` layer; see [`crate::value`]).

use cssparser::{
    AtRuleParser, CowRcStr, DeclarationParser, ParseError, Parser, ParserState,
    QualifiedRuleParser, RuleBodyItemParser, Token,
};

use crate::model::{CssValue, FlexError, ParseWarning};
use crate::value;

/// One parsed declaration before it is wrapped in [`Declaration`](crate::Declaration).
pub(crate) struct RawDecl {
    pub(crate) name: String,
    pub(crate) value: CssValue,
    pub(crate) important: bool,
    pub(crate) line: u32,
}

#[derive(Default)]
pub(crate) struct DeclCollector {
    pub(crate) decls: Vec<RawDecl>,
    pub(crate) warnings: Vec<ParseWarning>,
}

impl<'i> DeclarationParser<'i> for DeclCollector {
    type Declaration = RawDecl;
    type Error = FlexError;

    fn parse_value(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
        start: &ParserState,
    ) -> Result<RawDecl, ParseError<FlexError>> {
        let line = start.source_location().line + 1;
        let property = name.to_string();
        // `unicodeRange` is a lexical grammar of its own (`U+0020-U+007E`),
        // where CSS tokenization folds `+`/leading zeros into number
        // tokens; keep the declaration value's verbatim text instead.
        let value_start = input.position();
        let raw = collect_tokens(input);
        if property.eq_ignore_ascii_case("unicodeRange") {
            let text = input.slice_from(value_start).trim().to_string();
            return Ok(RawDecl {
                name: property,
                value: CssValue::IdentQuoted(text),
                important: false,
                line,
            });
        }
        match raws_to_value(&property, raw) {
            Ok((value, important)) => Ok(RawDecl {
                name: property,
                value,
                important,
                line,
            }),
            Err(error) => Err(ParseError::custom(error)),
        }
    }
}

impl AtRuleParser<'_> for DeclCollector {
    type Prelude = ();
    type AtRule = RawDecl;
    type Error = FlexError;
}

impl QualifiedRuleParser<'_> for DeclCollector {
    type Prelude = ();
    type QualifiedRule = RawDecl;
    type Error = FlexError;
}

impl RuleBodyItemParser<'_, RawDecl, FlexError> for DeclCollector {
    fn parse_declarations(&self) -> bool {
        true
    }
    fn parse_qualified(&self) -> bool {
        false
    }
}

/// Token stream with function bodies collected eagerly: `cssparser` yields
/// `Function(name)` and needs `parse_nested_block` for the arguments, which
/// cannot cross the `DeclarationParser` boundary, so arguments are
/// collected recursively here.
enum Raw {
    Ident(String),
    Str(String),
    Hash(String),
    Num(String),
    /// Percentage with the `%` marker kept (`"100%"`), for `rgb()`.
    Pct(String),
    /// Dimension value + unit (`11.0, "px"`).
    Dim(f32, String),
    /// `url(unquoted)`; `url("quoted")` arrives as `Func("url", …)`.
    Url(String),
    Func(String, Vec<Raw>),
    Delim(char),
    Colon,
    Comma,
    Other,
}

fn collect_tokens(input: &mut Parser<'_>) -> Vec<Raw> {
    let mut out = Vec::new();
    while let Ok(token) = input.next_including_whitespace_and_comments() {
        let token = token.clone();
        match token {
            Token::WhiteSpace(_) | Token::Comment(_) => {}
            Token::Ident(name) => out.push(Raw::Ident(name.to_string())),
            Token::QuotedString(value) => out.push(Raw::Str(value.to_string())),
            Token::Hash(value) | Token::IDHash(value) => {
                out.push(Raw::Hash(value.to_string()));
            }
            Token::Number {
                int_value, value, ..
            } => out.push(Raw::Num(if let Some(int) = int_value {
                int.to_string()
            } else {
                // Floats print Java-style (`1.0`, not Rust's `1`).
                let text = value.to_string();
                if text.contains(['.', 'e', 'E']) {
                    text
                } else {
                    format!("{text}.0")
                }
            })),
            Token::Percentage {
                unit_value,
                int_value,
                ..
            } => {
                let digits = match int_value {
                    Some(int) => int.to_string(),
                    None => (unit_value * 100.0).round().to_string(),
                };
                out.push(Raw::Pct(format!("{digits}%")));
            }
            Token::Dimension { value, unit, .. } => {
                out.push(Raw::Dim(value, unit.to_string()));
            }
            Token::UnquotedUrl(value) => out.push(Raw::Url(value.to_string())),
            Token::Function(name) => {
                let name = name.to_string();
                let args = input.parse_nested_block(|input| {
                    Ok::<_, ParseError<FlexError>>(collect_tokens(input))
                });
                match args {
                    Ok(args) => out.push(Raw::Func(name, args)),
                    Err(_) => out.push(Raw::Other),
                }
            }
            Token::Delim(mark) => out.push(Raw::Delim(mark)),
            Token::Colon => out.push(Raw::Colon),
            Token::Comma => out.push(Raw::Comma),
            // `(`/`[` blocks (never `{`, the value is delimited): skip the
            // contents and mark the value unsupported downstream.
            Token::ParenthesisBlock | Token::SquareBracketBlock => {
                let _: Result<(), ParseError<FlexError>> = input.parse_nested_block(|input| {
                    collect_tokens(input);
                    Ok(())
                });
                out.push(Raw::Other);
            }
            _ => out.push(Raw::Other),
        }
    }
    out
}

/// Turn a collected value into `(CssValue, important)`, mirroring
/// `Descriptor.getValueAsString`: comma-separated values become
/// [`CssValue::List`], a trailing `!important` sets the flag.
fn raws_to_value(property: &str, mut raw: Vec<Raw>) -> Result<(CssValue, bool), FlexError> {
    let mut important = false;
    if let [.., Raw::Delim('!'), Raw::Ident(flag)] = raw.as_slice()
        && flag.eq_ignore_ascii_case("important")
    {
        important = true;
        raw.truncate(raw.len() - 2);
    }
    // `fontFamily` (the dehyphenized name Java compares in
    // `StyleDef.extractProperties`, StyleDef.java:480-483) walks the
    // whole lexical chain: `processFontFamily` (StyleDef.java:550-559)
    // stores `"` + `Descriptor.getIdentAsString()` + `"`
    // (Descriptor.java:212-244: idents/strings concatenated, commas
    // bare, other units skipped when `getStringValue` throws).
    if property == "fontFamily" || property == "font-family" {
        let mut text = String::new();
        for token in &raw {
            match token {
                Raw::Ident(name) | Raw::Str(name) => text.push_str(name),
                Raw::Num(number) => text.push_str(number),
                Raw::Comma => text.push(','),
                Raw::Hash(_)
                | Raw::Pct(_)
                | Raw::Dim(..)
                | Raw::Url(_)
                | Raw::Func(..)
                | Raw::Delim(_)
                | Raw::Colon
                | Raw::Other => {}
            }
        }
        return Ok((CssValue::Quoted(value::quote_string(&text)), important));
    }
    // `unicodeRange` is handled verbatim in `parse_value` (CSS tokenization
    // folds its `+`/leading zeros into number tokens).
    let mut groups: Vec<&[Raw]> = Vec::new();
    let mut start = 0;
    for (index, token) in raw.iter().enumerate() {
        if matches!(token, Raw::Comma) {
            groups.push(&raw[start..index]);
            start = index + 1;
        }
    }
    groups.push(&raw[start..]);
    let mut values = Vec::with_capacity(groups.len());
    for group in groups {
        values.push(single_value(property, group)?);
    }
    if values.len() == 1 {
        let mut single = values;
        let value = single
            .pop()
            .ok_or_else(|| FlexError::ValueNotSupported(property.to_string()))?;
        Ok((value, important))
    } else {
        Ok((CssValue::List(values), important))
    }
}

/// One comma-separated item. Space-separated runs keep the first item the
/// way `getValueAsString` keeps the first lexical unit (`border: 1px solid
/// red` compiles to `"1"`); `/`-separated values are rejected.
fn single_value(property: &str, group: &[Raw]) -> Result<CssValue, FlexError> {
    if group.is_empty()
        || group
            .iter()
            .any(|token| matches!(token, Raw::Colon | Raw::Other | Raw::Delim('/')))
    {
        return Err(FlexError::ValueNotSupported(property.to_string()));
    }
    // Faithful to Java: trailing space-separated lexical units are ignored.
    raw_one(property, &group[0])
}

fn raw_one(property: &str, raw: &Raw) -> Result<CssValue, FlexError> {
    match raw {
        Raw::Ident(name) => value::ident_value(property, name),
        Raw::Str(text) => Ok(CssValue::Quoted(value::quote_string(text))),
        Raw::Hash(hash) => value::hash_to_color(hash)
            .map(CssValue::Color)
            .ok_or_else(|| FlexError::ValueNotSupported(format!("#{hash}"))),
        Raw::Num(number) => Ok(CssValue::Number(number.clone())),
        Raw::Pct(_) => Err(FlexError::ValueNotSupported(property.to_string())),
        Raw::Dim(number, unit) => {
            if let Some(px) = value::length_to_px(*number, unit) {
                Ok(CssValue::Length(px.to_string()))
            } else if let Some(time) = value::time_to_int(*number, unit) {
                Ok(CssValue::Number(time.to_string()))
            } else {
                Err(FlexError::ValueNotSupported(format!("{number}{unit}")))
            }
        }
        Raw::Url(url) => Ok(CssValue::Url(value::quote_string(url))),
        Raw::Func(name, args) => function_from_raw(property, name, args),
        Raw::Delim(_) | Raw::Colon | Raw::Comma | Raw::Other => {
            Err(FlexError::ValueNotSupported(property.to_string()))
        }
    }
}

/// Function values: `rgb()` folds to a color, `url("…")` to a quoted URL,
/// the rest keep `Name(arg, arg)` shape (`getListAsString` with
/// `quoteIdentifier=false`).
fn function_from_raw(property: &str, name: &str, args: &[Raw]) -> Result<CssValue, FlexError> {
    let mut groups: Vec<&[Raw]> = Vec::new();
    let mut start = 0;
    for (index, token) in args.iter().enumerate() {
        if matches!(token, Raw::Comma) {
            groups.push(&args[start..index]);
            start = index + 1;
        }
    }
    groups.push(&args[start..]);

    if name.eq_ignore_ascii_case("rgb") || name.eq_ignore_ascii_case("rgba") {
        let mut components = Vec::with_capacity(groups.len());
        for group in &groups {
            match *group {
                [Raw::Num(number)] => components.push(number.clone()),
                [Raw::Pct(percent)] => components.push(percent.clone()),
                _ => {
                    return Err(FlexError::ValueNotSupported(format!(
                        "{name}({})",
                        groups
                            .iter()
                            .map(|group| group_to_string(group))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )));
                }
            }
        }
        return value::rgb_function(&components)
            .map(CssValue::Color)
            .ok_or_else(|| FlexError::ValueNotSupported(format!("{name}(…)")));
    }
    if name.eq_ignore_ascii_case("url")
        && groups.len() == 1
        && let [Raw::Str(text)] = groups[0]
    {
        return Ok(CssValue::Url(value::quote_string(text)));
    }
    let mut rendered = Vec::with_capacity(groups.len());
    for group in &groups {
        rendered.push(function_arg(group)?);
    }
    value::function_value(property, name, rendered)
}

/// One function argument with `quoteIdentifier=false`: idents stay bare,
/// strings stay quoted. `=` and `/` both arrive as `SAC_OPERATOR_SLASH` in
/// Batik and render as `" = "` (`Embed(source = "a.swf")`); anything else
/// space-separated is `InvalidFormat`.
fn function_arg(group: &[Raw]) -> Result<String, FlexError> {
    let mut out = String::new();
    let mut first = true;
    let mut pending_eq = false;
    for token in group {
        if let Raw::Delim('=' | '/') = token {
            if first || pending_eq {
                return Err(FlexError::ValueNotSupported(group_to_string(group)));
            }
            pending_eq = true;
        } else {
            let scalar = scalar_arg(token)?;
            if pending_eq {
                out.push_str(" = ");
                pending_eq = false;
            } else if !first {
                return Err(FlexError::ValueNotSupported(group_to_string(group)));
            }
            out.push_str(&scalar);
            first = false;
        }
    }
    if first || pending_eq {
        return Err(FlexError::ValueNotSupported(group_to_string(group)));
    }
    Ok(out)
}

/// One scalar inside a function argument.
fn scalar_arg(token: &Raw) -> Result<String, FlexError> {
    match token {
        Raw::Ident(name) => Ok(name.clone()),
        Raw::Str(text) => Ok(value::quote_string(text)),
        Raw::Num(number) => Ok(number.clone()),
        Raw::Pct(percent) => Ok(percent.clone()),
        Raw::Hash(hash) => value::hash_to_color(hash)
            .ok_or_else(|| FlexError::ValueNotSupported(format!("#{hash}"))),
        Raw::Dim(number, unit) => {
            if let Some(px) = value::length_to_px(*number, unit) {
                Ok(px.to_string())
            } else {
                Err(FlexError::ValueNotSupported(format!("{number}{unit}")))
            }
        }
        Raw::Url(url) => Ok(value::quote_string(url)),
        Raw::Func(name, args) => Ok(function_from_raw("", name, args)?.to_flex_string()),
        Raw::Delim(_) | Raw::Colon | Raw::Comma | Raw::Other => Err(FlexError::ValueNotSupported(
            group_to_string(std::slice::from_ref(token)),
        )),
    }
}

fn group_to_string(group: &[Raw]) -> String {
    group
        .iter()
        .map(|token| match token {
            Raw::Ident(name) | Raw::Num(name) | Raw::Pct(name) => name.clone(),
            Raw::Str(text) => value::quote_string(text),
            Raw::Hash(hash) => format!("#{hash}"),
            Raw::Dim(number, unit) => format!("{number}{unit}"),
            Raw::Url(url) => format!("url({url})"),
            Raw::Func(name, args) => format!("{name}({})", group_to_string(args)),
            Raw::Delim(mark) => mark.to_string(),
            Raw::Colon => ":".to_string(),
            Raw::Comma => ",".to_string(),
            Raw::Other => "?".to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}
