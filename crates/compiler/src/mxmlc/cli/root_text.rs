//! Root-level character-data validation for MXML `Application`
//! documents (`ComponentBuilder` `''` declaration check).

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;

struct Scan<'a> {
    chars: &'a [char],
}

impl Scan<'_> {
    fn starts(&self, i: usize, pat: &str) -> bool {
        let p: Vec<char> = pat.chars().collect();
        self.chars.len() >= i + p.len() && self.chars[i..i + p.len()] == p[..]
    }

    fn find_from(&self, from: usize, pat: &str) -> Option<usize> {
        (from..self.chars.len()).find(|&i| self.starts(i, pat))
    }

    fn line_of(&self, offset: usize) -> u32 {
        u32::try_from(
            self.chars[..offset.min(self.chars.len())]
                .iter()
                .filter(|&&c| c == '\n')
                .count()
                + 1,
        )
        .unwrap_or(1)
    }
}

const MESSAGE: &str = "'' declaration must be contained within the <Declarations> tag, since it is not assignable to the default property's element type 'mx.core.IVisualElement'.";

fn block(path: &str, lines: &[&str], line: u32) -> DiagnosticBlock {
    DiagnosticBlock::generic(
        path,
        i32::try_from(line).unwrap_or(i32::MAX),
        false,
        MESSAGE,
        lines,
    )
    .with_code(ReportedCode::MxmlValidation)
}

/// Locate the root open tag: `(local name, index just past its `>`,
/// self-closing)`.
fn find_root(scan: &Scan<'_>) -> Option<(String, usize, bool)> {
    let mut i = 0usize;
    loop {
        let lt = scan.find_from(i, "<")?;
        if scan.starts(lt, "<?") {
            i = scan.find_from(lt, "?>")? + 2;
            continue;
        }
        if scan.starts(lt, "<!--") {
            i = scan.find_from(lt, "-->")? + 3;
            continue;
        }
        if scan.starts(lt, "<!") {
            i = scan.find_from(lt, ">")? + 1;
            continue;
        }
        let mut j = lt + 1;
        let mut name = String::new();
        while j < scan.chars.len() && scan.chars[j] != '>' && scan.chars[j].is_whitespace() {
            j += 1;
        }
        while j < scan.chars.len()
            && (scan.chars[j].is_ascii_alphanumeric()
                || matches!(scan.chars[j], '_' | '-' | '.' | ':'))
        {
            name.push(scan.chars[j]);
            j += 1;
        }
        // Skip to just past '>' (quotes respected).
        let mut quote: Option<char> = None;
        while j < scan.chars.len() {
            let c = scan.chars[j];
            if let Some(q) = quote {
                if c == q {
                    quote = None;
                }
            } else if c == '"' || c == '\'' {
                quote = Some(c);
            } else if c == '>' {
                break;
            }
            j += 1;
        }
        let local = name.rsplit(':').next().unwrap_or(&name).to_string();
        let self_closing = j > lt + 1 && scan.chars[j - 1] == '/';
        return Some((local, (j + 1).min(scan.chars.len()), self_closing));
    }
}

/// Index just past the next `>` (quotes respected) from `i`.
fn tag_end(scan: &Scan<'_>, i: usize) -> usize {
    let mut j = i;
    let mut quote: Option<char> = None;
    while j < scan.chars.len() {
        let c = scan.chars[j];
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
        } else if c == '>' {
            return j + 1;
        }
        j += 1;
    }
    scan.chars.len()
}

/// Root-level character-data errors for an `Application` document.
#[must_use]
pub(crate) fn root_text_errors(target: &str, text: &str) -> Vec<DiagnosticBlock> {
    let chars: Vec<char> = text.chars().collect();
    let scan = Scan { chars: &chars };
    let Some((local, mut i, self_closing)) = find_root(&scan) else {
        return Vec::new();
    };
    if local != "Application" {
        return Vec::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    let path = super::asc_blocks::display_path(target);
    let mut out = Vec::new();
    // A self-closing root has no content: trailing character data is
    // the parser's trailing-section diagnostic, not a root-text error.
    let mut depth: i32 = i32::from(!self_closing);
    while i < scan.chars.len() && depth > 0 {
        if scan.starts(i, "<!--") {
            let Some(end) = scan.find_from(i, "-->") else {
                break;
            };
            i = end + 3;
        } else if scan.starts(i, "<![CDATA[") {
            let Some(end) = scan.find_from(i, "]]>") else {
                break;
            };
            if depth == 1 {
                let content: String = scan.chars[i + 9..end].iter().collect();
                if let Some(off) = content.find(|c: char| !c.is_whitespace()) {
                    out.push(block(&path, &lines, scan.line_of(i + 9 + off)));
                }
            }
            i = end + 3;
        } else if scan.starts(i, "<?") {
            let Some(end) = scan.find_from(i, "?>") else {
                break;
            };
            i = end + 2;
        } else if scan.starts(i, "</") {
            let Some(end) = scan.find_from(i, ">") else {
                break;
            };
            depth -= 1;
            i = end + 1;
        } else if scan.chars[i] == '<' {
            let end = tag_end(&scan, i);
            let self_closing = end > i + 1 && scan.chars[end - 2] == '/';
            if !self_closing {
                depth += 1;
            }
            i = end;
        } else {
            let start = i;
            while i < scan.chars.len() && scan.chars[i] != '<' {
                i += 1;
            }
            if depth == 1 {
                let segment: String = scan.chars[start..i].iter().collect();
                if let Some(off) = segment.find(|c: char| !c.is_whitespace()) {
                    out.push(block(&path, &lines, scan.line_of(start + off)));
                }
            }
        }
    }
    out
}
