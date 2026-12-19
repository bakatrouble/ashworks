//! Flag state and Java string helpers (`Main.java` statics).
//!
//! The reference keeps every switch in one mutable static set
//! mutated while scanning argv left to right; a filespec compiles
//! with the state accumulated up to its own token. The port keeps
//! the same single-pass shape: [`Flags`] is snapshotted per file.

/// Accumulated `Main` statics. Defaults mirror `Main.java:38-77`.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Main statics are independent switches, not a state machine"
)]
pub struct Flags {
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

impl Default for Flags {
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

impl Flags {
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

/// Reference help text (`Main.handleFile` do_help branch,
/// `Version.getVersion()/getBuild()` = `1.0` / `20171115`).
pub const HELP_TEXT: &str = "ActionScript 3.0 for AVM+\nversion 1.0 build 20171115\nCopyright 2017 The Apache Software Foundation\nAll rights reserved\n\nUsage:\n  asc {-AS3|-ES|-d|-f|-h|-i|-import <filename>|-in <filename>|-m|-p}* filespec\n  -AS3 = use the AS3 class based object model for greater performance and better error reporting\n  -ES = use the ECMAScript edition 3 prototype based object model to allow dynamic overriding of prototype properties\n  -d = emit debug info into the bytecode\n  -f = print the flow graph to standard out\n  -h = print this message\n  -i = write intermediate code to the .il file\n  -import <filename> = make the packages in the\n       specified file available for import\n  -in <filename> = include the specified filename\n       (multiple -in arguments allowed)\n  -m = write the avm+ assembly code to the .il file\n  -p = write parse tree to the .p file\n  -md = emit metadata information into the bytecode\n  -warnings = warn on common actionscript mistakes\n  -strict = treat undeclared variable and method access as errors\n  -sanity = system-independent error/warning output -- appropriate for sanity testing\n  -log = redirect all error output to a logfile\n  -exe <avmplus path> = emit an EXE file (projector)\n  -swf classname,width,height[,fps] = emit a SWF file\n  -language = set the language for output strings {EN|FR|DE|IT|ES|JP|KR|CN|TW}\n  -optimize = produced an optimized abc file\n  -config ns::name=value = define a configuration value in the namespace ns\n  -use <namespace> = automatically use a namespace when compiling this code\n  -avmtarget <vm version number> = emit bytecode for a specific VM version, 1 is AVM1, 2 is AVM2, etc\n\n";
