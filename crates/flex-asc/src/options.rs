//! Flag state and Java string helpers (`Main.java` statics).
//!
//! The reference keeps every switch in one mutable static set
//! mutated while scanning argv left to right; a filespec compiles
//! with the state accumulated up to its own token. The port keeps
//! the same single-pass shape: [`Options`] is snapshotted per file.

/// Accumulated `Main` statics. Defaults mirror `Main.java:38-77`.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Main statics are independent switches, not a state machine"
)]
pub struct Options {
    pub show_parsetrees: bool,
    pub show_instructions: bool,
    pub show_machinecode: bool,
    pub show_linenums: bool,
    pub show_bytes: bool,
    /// `-f`: **gated** — the reference prints the `FlowAnalyzer`
    /// flow graph to stdout (`FlowGraphEmitter.java:498-509`);
    /// no emitter-call port exists in `asc-frontend`, so the flag
    /// is accepted and prints nothing (see
    /// `docs/workflow/asc-followups.md`).
    pub show_flow: bool,
    pub emit_debug_info: bool,
    pub emit_doc_info: bool,
    pub emit_metadata: bool,
    pub make_movieclip: bool,
    pub lint_mode: bool,
    pub use_static_semantics: bool,
    pub sanity_mode: bool,
    pub log: bool,
    pub dialect: i32,
    pub target: i32,
    pub optimize: bool,
    pub future_abc: bool,
    pub swf_options: String,
    pub language: String,
    pub avmplus_exe: Option<String>,
    pub include_filespecs: Vec<String>,
    pub import_filespecs: Vec<String>,
    pub use_namespaces: Vec<String>,
    /// `-config ns::name=value` entries (`Main.parseConfigVar`).
    pub config_vars: Vec<(String, String, String)>,
    /// `-o2…` optimizer configs; `Some` once any `-o2…` token was
    /// seen (even with no entries — the reference crashes then).
    pub optimizer_configs: Option<Vec<(String, String)>>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            show_parsetrees: false,
            show_instructions: false,
            show_machinecode: false,
            show_linenums: false,
            show_bytes: false,
            show_flow: false,
            emit_debug_info: false,
            emit_doc_info: false,
            emit_metadata: false,
            make_movieclip: false,
            lint_mode: false,
            use_static_semantics: false,
            sanity_mode: false,
            log: false,
            dialect: 9,
            target: 2,
            optimize: false,
            future_abc: false,
            swf_options: String::new(),
            language: "EN".to_string(),
            avmplus_exe: None,
            include_filespecs: Vec::new(),
            import_filespecs: Vec::new(),
            use_namespaces: Vec::new(),
            config_vars: Vec::new(),
            optimizer_configs: None,
        }
    }
}

impl Options {
    /// `NS::name` defines for the parser (`-define` pairs in any
    /// config namespace, keyed `NS::name`).
    #[must_use]
    pub fn defines(&self) -> Vec<(String, String)> {
        self.config_vars
            .iter()
            .map(|(ns, name, value)| (format!("{ns}::{name}"), value.clone()))
            .collect()
    }
}

/// Java `String.trim()`: strips chars `<= U+0020` from both ends.
#[must_use]
pub fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// Java `String.substring(from)` (UTF-16 units; ASCII fast path
/// covers every realistic flag token).
#[must_use]
pub fn substring_from(s: &str, from: usize) -> &str {
    match s.char_indices().nth(from) {
        Some((byte, _)) => &s[byte..],
        None => "",
    }
}

/// Java `flag.length()` (UTF-16 units).
#[must_use]
pub fn java_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Java `flag.charAt(n)` as a `char` (`None` past the end).
#[must_use]
pub fn char_at(s: &str, n: usize) -> Option<char> {
    s.encode_utf16()
        .nth(n)
        .map(|u| char::from_u32(u32::from(u)).unwrap_or('\u{FFFD}'))
}

/// Java `Integer.parseInt` (optional sign, ASCII digits, i32 range).
#[must_use]
pub fn java_parse_int(s: &str) -> Option<i32> {
    let (sign, digits) = match s.strip_prefix('-') {
        Some(rest) => (-1i64, rest),
        None => match s.strip_prefix('+') {
            Some(rest) => (1i64, rest),
            None => (1i64, s),
        },
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let magnitude: i64 = digits.parse().ok()?;
    let value = sign * magnitude;
    i32::try_from(value).ok()
}

/// `Main.parseConfigVar`: `ns::name=value` split, `None` when the
/// `::` or the following `=` is missing.
#[must_use]
pub fn parse_config_var(s: &str) -> Option<(String, String, String)> {
    let ns_end = s.find("::")?;
    let ns = &s[..ns_end];
    let after = &s[ns_end + 2..];
    let eq = after.find('=')?;
    Some((
        ns.to_string(),
        after[..eq].to_string(),
        after[eq + 1..].to_string(),
    ))
}
