//! Script-body member scans for scaffold suppression
//! (`ImplementationCompiler` AST merge: a Script `initialize`
//! definition replaces the scaffold member of the same name).

/// Whether any hoisted Script body defines a plain `function
/// initialize(` member (comments and string literals stripped first).
/// Java builds the generated class as an AST, where a Script member
/// replaces the scaffold member of the same name — the text emitter
/// must drop its own `initialize()` or the ASC parser reports a
/// duplicate instead of the reference's override diagnostics
/// (`ImplementationCompiler` AST merge; `ClassDef.vm:190-232` is the
/// text rendering of the merged model, not a second definition).
fn script_defines_initialize(scripts: &[String]) -> bool {
    scripts.iter().any(|script| {
        let clean = strip_comments_strings(script);
        let toks = identifier_tokens(&clean);
        toks.iter()
            .enumerate()
            .any(|(i, tok)| tok == "function" && is_named_decl(&toks, i, "initialize"))
    })
}

/// Whether any hoisted Script body defines a `set moduleFactory(`
/// setter (the scaffold `moduleFactory` setter is replaced the
/// same way `initialize` is).
fn script_defines_module_factory(scripts: &[String]) -> bool {
    scripts.iter().any(|script| {
        let clean = strip_comments_strings(script);
        let toks = identifier_tokens(&clean);
        toks.iter()
            .enumerate()
            .any(|(i, tok)| tok == "set" && is_named_decl(&toks, i, "moduleFactory"))
    })
}

/// At a `function`/`set` token index: skip AS3 member modifiers,
/// then the name must be `name` followed by `(`.
fn is_named_decl(toks: &[String], func_at: usize, name: &str) -> bool {
    let mut j = func_at + 1;
    while j < toks.len()
        && matches!(
            toks[j].as_str(),
            "public" | "private" | "protected" | "internal" | "override" | "final" | "static" | "*"
        )
    {
        j += 1;
    }
    toks.get(j).is_some_and(|n| n == name) && toks.get(j + 1).is_some_and(|n| n == "(")
}

/// Identifier/`(` tokens of a comment/string-stripped script body.
fn identifier_tokens(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_alphabetic() || c == '_' || c == '$' {
            let mut tok = String::new();
            tok.push(c);
            while let Some(&n) = chars.peek() {
                if n.is_ascii_alphanumeric() || n == '_' || n == '$' {
                    tok.push(chars.next().unwrap_or(' '));
                } else {
                    break;
                }
            }
            out.push(tok);
        } else if c == '(' {
            out.push("(".to_string());
        }
    }
    out
}

/// Blank out `//`/`/* */` comments and `'...'`/`"..."` literals
/// (newlines preserved), so name scans cannot fire inside them.
#[expect(
    clippy::cognitive_complexity,
    reason = "one arm per scanner mode, mirroring the ASC scanner states"
)]
fn strip_comments_strings(text: &str) -> String {
    #[derive(PartialEq, Clone, Copy)]
    enum Mode {
        Code,
        LineComment,
        BlockComment,
        SingleQuote,
        DoubleQuote,
    }
    let mut mode = Mode::Code;
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match mode {
            Mode::Code => match c {
                '/' if chars.peek() == Some(&'/') => {
                    chars.next();
                    out.push_str("  ");
                    mode = Mode::LineComment;
                }
                '/' if chars.peek() == Some(&'*') => {
                    chars.next();
                    out.push_str("  ");
                    mode = Mode::BlockComment;
                }
                '\'' => {
                    out.push(' ');
                    mode = Mode::SingleQuote;
                }
                '"' => {
                    out.push(' ');
                    mode = Mode::DoubleQuote;
                }
                _ => out.push(c),
            },
            Mode::LineComment => {
                out.push(if c == '\n' { '\n' } else { ' ' });
                if c == '\n' {
                    mode = Mode::Code;
                }
            }
            Mode::BlockComment => {
                out.push(if c == '\n' { '\n' } else { ' ' });
                if c == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    out.push(' ');
                    mode = Mode::Code;
                }
            }
            Mode::SingleQuote | Mode::DoubleQuote => {
                let quote = if mode == Mode::SingleQuote { '\'' } else { '"' };
                out.push(if c == '\n' { '\n' } else { ' ' });
                if c == '\\' {
                    if let Some(escaped) = chars.next() {
                        out.push(if escaped == '\n' { '\n' } else { ' ' });
                    }
                } else if c == quote {
                    mode = Mode::Code;
                }
            }
        }
    }
    out
}

/// Whether the class should emit the scaffold `initialize()`
/// override: suppressed when a Script body already defines
/// `initialize` (the Java AST merge keeps only the Script member).
pub(crate) fn wants_initialize(scripts: &[String]) -> bool {
    !script_defines_initialize(scripts)
}

/// Whether the class should emit the scaffold `moduleFactory`
/// setter block: suppressed when a Script body already defines
/// the setter.
pub(crate) fn wants_module_factory(scripts: &[String]) -> bool {
    !script_defines_module_factory(scripts)
}
