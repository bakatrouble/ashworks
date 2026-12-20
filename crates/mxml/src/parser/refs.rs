//! Entity/character-reference validation over source slices
//! (Xerces `XMLDocumentFragmentScannerMMImpl` reference rules,
//! messages from `XMLMessages.properties`).

use super::ParseError;
use super::checks::position_after;

const PREDEFINED_ENTITIES: [&str; 5] = ["amp", "lt", "gt", "quot", "apos"];
const ELEMENT_CONTENT_INVALID: &str = "An invalid XML character (Unicode: {value:#x}) was found in the element content of the document.";

pub(super) fn scanner_error(
    source: &str,
    offset: usize,
    message: String,
    colon: bool,
) -> ParseError {
    let (line, col) = position_after(source, offset);
    ParseError::ScannerError {
        message,
        line,
        col,
        colon,
    }
}

pub(super) fn char_at(source: &str, offset: usize) -> Option<char> {
    source.get(offset..).and_then(|s| s.chars().next())
}

/// NCName start for the ASCII repertoire (non-ASCII is accepted
/// wholesale: the XML NameStartChar ranges beyond ASCII alphabetic
/// are not worth false-rejecting valid exotic names over).
pub(super) fn is_nc_name_start(c: char) -> bool {
    !c.is_ascii() || c.is_ascii_alphabetic() || c == '_'
}

pub(super) fn is_name_start(c: char) -> bool {
    !c.is_ascii() || c.is_ascii_alphabetic() || matches!(c, '_' | ':')
}

pub(super) fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':')
}

/// XML 1.0 `Char` production (`validity` of character references and
/// literal characters): tab/LF/CR, `0x20..0xD7FF`, `0xE000..0xFFFD`,
/// `0x10000..0x10FFFF`.
fn is_valid_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}')
}

fn invalid_char_message(c: char) -> String {
    ELEMENT_CONTENT_INVALID.replace("{value:#x}", &format!("{:#x}", c as u32))
}

/// One `&…;` reference at `source[amp]`: `Ok(next)` is the offset just
/// past the `;`. Error positions follow the Xerces scanner: immediate
/// faults at the offending character, not-declared/invalid-character
/// faults just past the `;` (`EntityNotDeclared` is reported by
/// `XMLDocumentFragmentScannerMMImpl.java:1296-1300`).
pub(super) fn parse_reference(source: &str, amp: usize) -> Result<usize, ParseError> {
    let bytes = source.as_bytes();
    let err = |offset: usize, message: String| scanner_error(source, offset, message, false);
    let Some(first) = char_at(source, amp + 1) else {
        return Err(err(
            amp + 1,
            "The entity name must immediately follow the '&' in the entity reference.".to_string(),
        ));
    };
    if first == '#' {
        return parse_char_reference(source, amp);
    }
    if !is_name_start(first) {
        return Err(err(
            amp + 1,
            "The entity name must immediately follow the '&' in the entity reference.".to_string(),
        ));
    }
    let mut end = amp + 1;
    while let Some(c) = char_at(source, end) {
        if !is_name_char(c) {
            break;
        }
        end += c.len_utf8();
    }
    let name = &source[amp + 1..end];
    if bytes.get(end) != Some(&b';') {
        return Err(err(
            end,
            format!("The reference to entity \"{name}\" must end with the ';' delimiter."),
        ));
    }
    if !PREDEFINED_ENTITIES.contains(&name) {
        return Err(err(
            end + 1,
            format!("The entity \"{name}\" was referenced, but not declared."),
        ));
    }
    Ok(end + 1)
}

fn parse_char_reference(source: &str, amp: usize) -> Result<usize, ParseError> {
    let bytes = source.as_bytes();
    let err = |offset: usize, message: String| scanner_error(source, offset, message, false);
    let mut digits_start = amp + 2;
    let radix = if bytes.get(digits_start) == Some(&b'x') {
        digits_start += 1;
        16
    } else {
        10
    };
    let is_digit = |b: u8| {
        if radix == 16 {
            b.is_ascii_hexdigit()
        } else {
            b.is_ascii_digit()
        }
    };
    let mut end = digits_start;
    while bytes.get(end).is_some_and(|b| is_digit(*b)) {
        end += 1;
    }
    if end == digits_start {
        let message = if radix == 16 {
            "A hexadecimal representation must immediately follow the \"&#x\" in a character reference."
        } else {
            "A decimal representation must immediately follow the \"&#\" in a character reference."
        };
        return Err(err(end, message.to_string()));
    }
    if bytes.get(end) != Some(&b';') {
        return Err(err(
            end,
            "The character reference must end with the ';' delimiter.".to_string(),
        ));
    }
    let repr = &source[amp..end];
    let value = u32::from_str_radix(&source[digits_start..end], radix).unwrap_or(u32::MAX);
    let valid = char::from_u32(value).is_some_and(is_valid_xml_char);
    if !valid {
        return Err(err(
            end + 1,
            format!("Character reference \"{repr}\" is an invalid XML character."),
        ));
    }
    Ok(end + 1)
}

/// First entity/character-reference fault in `source[start..end]`
/// (text content rules: `&` faults and invalid literal characters).
pub(crate) fn scan_text_region(
    source: &str,
    start: usize,
    end: usize,
    stray_markup: bool,
) -> Option<ParseError> {
    let bytes = source.as_bytes();
    let mut i = start;
    while i < end {
        match bytes[i] {
            b'&' => match parse_reference(source, i) {
                Ok(next) => i = next,
                Err(error) => return Some(error),
            },
            b'<' if stray_markup => {
                let markup_start = char_at(source, i + 1)
                    .is_some_and(|c| is_nc_name_start(c) || matches!(c, '!' | '?' | '/'));
                if markup_start {
                    return None;
                }
                return Some(scanner_error(
                    source,
                    i + 1,
                    "Invalid character or markup found. \
                     Try surrounding your code with a CDATA block."
                        .to_string(),
                    true,
                ));
            }
            _ => {
                let c = char_at(source, i)?;
                if !is_valid_xml_char(c) {
                    return Some(scanner_error(source, i, invalid_char_message(c), false));
                }
                i += c.len_utf8();
            }
        }
    }
    None
}

/// First invalid literal XML character in `source[start..end]`.
pub(crate) fn scan_invalid_chars(source: &str, start: usize, end: usize) -> Option<ParseError> {
    let mut i = start;
    while i < end {
        let c = char_at(source, i)?;
        if !is_valid_xml_char(c) {
            return Some(scanner_error(source, i, invalid_char_message(c), false));
        }
        i += c.len_utf8();
    }
    None
}
