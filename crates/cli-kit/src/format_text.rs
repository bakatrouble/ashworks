//! `ConfigurationBuffer.formatText`: the reference text-
//! wrapping loop (`ConfigurationBuffer.java:1302-1432`),
//! ported literally and shared by every `usage` surface
//! (`flex_cli_kit::help` re-exports it).

/// `ConfigurationBuffer.formatText` ported literally (the
/// reference wrapping loop, `ConfigurationBuffer.java:
/// 1302-1432`; shared by every `usage` surface).
#[expect(
    clippy::cognitive_complexity,
    reason = "literal port of the reference wrapping loop (ConfigurationBuffer.java:1302-1432)"
)]
#[must_use]
pub fn format_text(input: &str, columns: usize) -> Vec<String> {
    let chars: Vec<char> = input.chars().collect();
    let substr = |from: i64, to: i64| -> String {
        chars[usize::try_from(from).unwrap_or(0)..usize::try_from(to).unwrap_or(0)]
            .iter()
            .collect()
    };
    let mut lines: Vec<String> = Vec::new();
    if chars.is_empty() {
        return lines;
    }
    let cols = i64::try_from(columns).unwrap_or(i64::MAX);
    let mut current: i64 = 0;
    let mut line_start: i64 = -1;
    let mut line_end: i64 = -1;
    let mut word_start: i64 = -1;
    let mut start = true;
    let mut preserve = true;
    let len = i64::try_from(chars.len()).unwrap_or(0);
    loop {
        if current < len {
            let ch = chars[usize::try_from(current).unwrap_or(0)];
            let newline = ch == '\n';
            let printable = (preserve && !newline) || !ch.is_whitespace();
            if start {
                if printable {
                    if line_start == -1 {
                        line_start = current;
                    }
                    word_start = current;
                    start = false;
                } else {
                    if newline && line_start != -1 {
                        lines.push(substr(line_start, current));
                        line_start = -1;
                    } else if newline {
                        lines.push(String::new());
                    }
                    current += 1;
                }
            } else {
                preserve = false;
                if printable {
                    current += 1;
                } else {
                    let word_end = current;
                    if line_end == -1 {
                        line_end = current;
                    }
                    if word_end - line_start < cols {
                        if newline {
                            lines.push(substr(line_start, current));
                            line_start = -1;
                            line_end = -1;
                            word_start = -1;
                            start = true;
                            preserve = true;
                            current += 1;
                        } else {
                            start = true;
                            line_end = current;
                        }
                    } else {
                        lines.push(substr(line_start, line_end));
                        line_start = word_start;
                        line_end = -1;
                        word_start = -1;
                        start = true;
                        if newline {
                            preserve = true;
                        }
                    }
                }
            }
        } else {
            if line_start != -1 {
                let word_end = current;
                let effective_end = if line_end == -1 { current } else { line_end };
                if word_end - line_start < cols || word_end == effective_end {
                    lines.push(substr(line_start, word_end));
                } else {
                    lines.push(substr(line_start, effective_end));
                    lines.push(substr(word_start, word_end));
                }
            }
            break;
        }
    }
    lines
}
