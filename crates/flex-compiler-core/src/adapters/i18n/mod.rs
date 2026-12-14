//! `I18nCompiler` adapter: `.properties` → `ResourceBundle` subclasses.
//!
//! Java counterparts: `flex2.compiler.i18n.I18nCompiler`
//! (`parse1` per-locale `TranslationInfo` via `PropertyTranslationFormat`,
//! `transform` codegen of one `<locale>$<short>_properties` class per
//! locale extending `mx.resources.ResourceBundle`), `I18nUtils.getClassName`
//! (`{locale}${bundle}_properties`) and `bundleNameFromClassName`.
//!
//! Each `.properties` source compiles to one AS3 unit containing one
//! generated class per configured locale (like `transform(Source,
//! TranslationInfo[])` emitting every locale into a single `TextFile`).
//! The classes feed the normal ASC → ABC path via `finish_generate_with`, so
//! link input is genuine ABC. Per-locale bundle *files*
//! (`ResourceBundlePath`: `locale/en_US/foo.properties`) arrive as separate
//! sources; each contributes its own locale entry and all locales merge in
//! `generate` through the configured locale list (missing locale files
//! contribute empty content, like a missing translation set).
//!
//! Deliberate gaps (noted, not hidden):
//!
//! * Resolvable `@Embed` values (`AtEmbed`) stay verbatim text:
//!   `archiveClassesAndAssets` transcoding is `flex-media` work.
//!   Unresolvable embed sources log the Java `InvalidEmbed` error
//!   twice (`AtEmbed.java:492-493` legacy double-log plus
//!   `create(...):263`).
//! * `I18nCompiler`'s `generatedDir` write goes through
//!   `PreLinkConfig.keep_generated` like the other generated units.

use super::asc_lower::finish_generate_with;
use super::{fail, file_stem};
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};

/// `I18nCompiler` codegen path (slot [`CompilerSlot::I18n`]).
#[derive(Debug, Clone)]
pub struct I18nAdapter {
    /// `-locale` values (default `en_US`, like the shipped config).
    pub locales: Vec<String>,
    /// `-keep-generated-actionscript` config; `None` writes nothing.
    keep_generated: Option<crate::codegen::PreLinkConfig>,
    /// `-compiler.keep-as3-metadata` names `Embed` (`BytecodeEmitter`
    /// `keepEmbed` gate) for generated units.
    keep_embed_metadata: bool,
    /// `-compiler.resource-hack` (`CompilerConfiguration.java:1502-1520`):
    /// bundle constructors call `super()` with no arguments.
    resource_hack: bool,
    /// Compatibility version below 3.0 (`PropertyText.flex2Compatible`,
    /// `MxmlConfiguration.VERSION_3_0`): `=`-only terminators, bad-char
    /// removal, unescaped codegen. Unreachable via `bin/mxmlc` (the
    /// accepted major range is 3..=4, `MxmlConfiguration.java:69-70`).
    flex2_compatible: bool,
}

impl Default for I18nAdapter {
    fn default() -> Self {
        Self {
            locales: vec!["en_US".to_string()],
            keep_generated: None,
            keep_embed_metadata: false,
            resource_hack: false,
            flex2_compatible: false,
        }
    }
}

impl I18nAdapter {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with_locales(locales: Vec<String>) -> Self {
        if locales.is_empty() {
            Self::default()
        } else {
            Self {
                locales,
                keep_generated: None,
                keep_embed_metadata: false,
                resource_hack: false,
                flex2_compatible: false,
            }
        }
    }

    /// Adapter that also writes kept bundle sources under
    /// `-keep-generated-actionscript` (`I18nCompiler` write site).
    #[must_use]
    pub fn with_keep_generated(mut self, config: crate::codegen::PreLinkConfig) -> Self {
        self.keep_generated = Some(config);
        self
    }

    /// Set the `Embed` keep gate for generated-unit emission.
    #[must_use]
    pub fn with_keep_embed_metadata(mut self, keep: bool) -> Self {
        self.keep_embed_metadata = keep;
        self
    }

    /// Set the `-compiler.resource-hack` gate (`I18nCompiler.codegenSuper`,
    /// `I18nCompiler.java:417-432`).
    #[must_use]
    pub fn with_resource_hack(mut self, hack: bool) -> Self {
        self.resource_hack = hack;
        self
    }

    /// Set flex2 compatibility from the mxml compatibility-version
    /// string (packed `< VERSION_3_0`, `0x03000000`, like
    /// `MxmlConfiguration.getCompatibilityVersion`).
    #[must_use]
    pub fn with_compatibility_version(mut self, version: Option<&str>) -> Self {
        self.flex2_compatible = version.is_some_and(|v| {
            let mut triple = [0u32; 3];
            for (slot, part) in triple.iter_mut().zip(v.split('.')) {
                match part.trim().parse::<u32>() {
                    Ok(value) => *slot = value,
                    Err(_) => return false,
                }
            }
            let packed = (triple[0] << 24) + (triple[1] << 16) + triple[2];
            packed != 0 && packed < 0x0300_0000
        });
        self
    }
}

/// Bundle short name from a source path (`core.properties` → `core`).
#[must_use]
pub fn bundle_short_name(source_name: &str) -> String {
    file_stem(source_name)
}

/// Compiled bundle class name (`I18nUtils.getClassName`):
/// `<locale>$<bundle>_properties` (e.g. `en_US$core_properties`).
#[must_use]
pub fn bundle_class_name(locale: &str, bundle: &str) -> String {
    format!("{locale}${bundle}_properties")
}

/// Package for the generated unit: parent directories joined with `.`
/// (sanitized like the MXML adapter), dropping everything through the
/// `locale` segment and a trailing locale dir
/// (`locale/en_US/foo.properties` → `""`; absolute framework paths
/// anchor at `locale` too, like the reference's relative path).
#[must_use]
pub fn bundle_package(source_name: &str) -> String {
    let normalized = source_name.replace('\\', "/");
    let mut parts: Vec<&str> = normalized.split('/').collect();
    parts.pop();
    if let Some(locale_at) = parts.iter().position(|part| *part == "locale") {
        parts.drain(..=locale_at);
    }
    let mut cleaned: Vec<String> = Vec::new();
    for part in parts {
        if !part.is_empty() {
            cleaned.push(part.to_string());
        }
    }
    // Drop a trailing locale dir (`en_US`, `ja_JP`).
    if let Some(last) = cleaned.last()
        && is_locale_dir(last)
    {
        cleaned.pop();
    }
    cleaned
        .into_iter()
        .map(|p| sanitize_segment(&p))
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(".")
}

fn is_locale_dir(segment: &str) -> bool {
    let bytes = segment.as_bytes();
    bytes.len() == 5
        && bytes[2] == b'_'
        && bytes[..2].iter().all(u8::is_ascii_alphabetic)
        && bytes[3..].iter().all(u8::is_ascii_alphabetic)
}

fn sanitize_segment(part: &str) -> String {
    let mut out = String::with_capacity(part.len());
    for (index, char) in part.chars().enumerate() {
        if char.is_ascii_alphanumeric() || char == '_' {
            if index == 0 && char.is_ascii_digit() {
                out.push('_');
            }
            out.push(char);
        } else if out.is_empty() || !out.ends_with('_') {
            out.push('_');
        }
    }
    out
}

mod order;
mod props;

pub use props::{PropEntry, PropValue, parse_properties, parse_properties_detailed};

/// Escape a value for an AS3 double-quoted string literal: port of
/// `I18nCompiler.escape` (`I18nCompiler.java:480-485`), i.e.
/// `StringUtils.formatString` (`flash/util/StringUtils.java:437-490`)
/// with the outer quotes stripped back off. A backslash directly
/// before `u` stays single (Java quirk); other control characters
/// below `' '` become `\x<N>X` with the decimal code.
#[must_use]
pub fn escape_as_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if chars.peek() == Some(&'u') {
                    out.push('\\');
                } else {
                    out.push_str("\\\\");
                }
            }
            '"' => out.push_str("\\\""),
            '\u{0008}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\u{000C}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\x{}X", c as u32));
            }
            _ => out.push(c),
        }
    }
    out
}

/// Emit typed bundle source (`I18nCompiler.transform` +
/// `codegenContent`/`codegenImports`/`codegenSuper`,
/// `I18nCompiler.java:310-474`): `ClassReference` values render as the
/// bare class name (or `null`) with an added import, plain text is
/// quoted/escaped unless flex2-compatible, resolvable `Embed`
/// directives stay verbatim quoted text (the documented gap above).
#[must_use]
pub fn emit_bundle_source_typed(
    package: &str,
    short: &str,
    per_locale: &[(String, Vec<PropEntry>)],
    resource_hack: bool,
    flex2_compatible: bool,
) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(out, "package {package}");
    out.push_str("{\n\n");
    out.push_str("import mx.resources.ResourceBundle;\n");
    if let Some((_, entries)) = per_locale.first() {
        let mut seen: Vec<&str> = Vec::new();
        for entry in entries {
            if let PropValue::ClassRef(Some(name)) = &entry.value
                && !seen.contains(&name.as_str())
            {
                seen.push(name.as_str());
                let _ = writeln!(out, "import {name};");
            }
        }
    }
    out.push_str("\n");
    for (locale, entries) in per_locale {
        let class_name = bundle_class_name(locale, short);
        out.push_str("[ExcludeClass]\n\n");
        let _ = writeln!(out, "public class {class_name} extends ResourceBundle");
        out.push_str("{\n");
        let _ = writeln!(out, "    public function {class_name}()");
        out.push_str("    {\n");
        if resource_hack {
            out.push_str("        super();\n");
        } else {
            let _ = writeln!(out, "        super(\"{locale}\", \"{short}\");");
        }
        out.push_str("    }\n\n");
        out.push_str("    override protected function getContent():Object\n");
        out.push_str("    {\n");
        out.push_str("        var content:Object =\n");
        out.push_str("        {\n");
        let keys: Vec<String> = entries.iter().map(|e| e.key.clone()).collect();
        let ordered: Vec<&PropEntry> = order::chm_iteration_order(&keys)
            .into_iter()
            .map(|index| &entries[index])
            .collect();
        for (index, entry) in ordered.iter().enumerate() {
            let comma = if index + 1 < ordered.len() { "," } else { "" };
            let key = if flex2_compatible {
                entry.key.clone()
            } else {
                escape_as_string(&entry.key)
            };
            let rendered = match &entry.value {
                PropValue::Text(value) | PropValue::Embed(value) => {
                    if flex2_compatible {
                        format!("\"{value}\"")
                    } else {
                        format!("\"{}\"", escape_as_string(value))
                    }
                }
                PropValue::ClassRef(Some(name)) => name.clone(),
                PropValue::ClassRef(None) => "null".to_string(),
            };
            let _ = writeln!(out, "            \"{key}\": {rendered}{comma}");
        }
        out.push_str("        };\n");
        out.push_str("        return content;\n");
        out.push_str("    }\n");
        out.push_str("}\n\n");
    }
    out.push_str("}\n");
    out
}

/// Emit the generated AS3 for one bundle short name across locales: a
/// single `package` block with one `ResourceBundle` subclass per locale
/// (port of `I18nCompiler.transform(Source, TranslationInfo[])`).
#[must_use]
pub fn emit_bundle_source(
    package: &str,
    short: &str,
    per_locale: &[(String, Vec<(String, String)>)],
) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(out, "package {package}");
    out.push_str("{\n\n");
    out.push_str("import mx.resources.ResourceBundle;\n\n");
    for (locale, entries) in per_locale {
        let class_name = bundle_class_name(locale, short);
        out.push_str("[ExcludeClass]\n\n");
        let _ = writeln!(out, "public class {class_name} extends ResourceBundle");
        out.push_str("{\n");
        let _ = writeln!(out, "    public function {class_name}()");
        out.push_str("    {\n");
        let _ = writeln!(out, "        super(\"{locale}\", \"{short}\");");
        out.push_str("    }\n\n");
        out.push_str("    override protected function getContent():Object\n");
        out.push_str("    {\n");
        out.push_str("        var content:Object =\n");
        out.push_str("        {\n");
        // Java iterates the `Properties` entry set (modern JDKs back
        // it with a `ConcurrentHashMap`): bucket order over first-seen
        // keys (later duplicates overwrite in place).
        let mut deduped: Vec<(String, String)> = Vec::new();
        for (key, value) in entries {
            if let Some(slot) = deduped.iter_mut().find(|(known, _)| known == key) {
                slot.1.clone_from(value);
            } else {
                deduped.push((key.clone(), value.clone()));
            }
        }
        let keys: Vec<String> = deduped.iter().map(|(key, _)| key.clone()).collect();
        let ordered: Vec<&(String, String)> = order::chm_iteration_order(&keys)
            .into_iter()
            .map(|index| &deduped[index])
            .collect();
        for (index, (key, value)) in ordered.iter().enumerate() {
            let comma = if index + 1 < ordered.len() { "," } else { "" };
            let _ = writeln!(
                out,
                "            \"{}\": \"{}\"{comma}",
                escape_as_string(key),
                escape_as_string(value)
            );
        }
        out.push_str("        };\n");
        out.push_str("        return content;\n");
        out.push_str("    }\n");
        out.push_str("}\n\n");
    }
    out.push_str("}\n");
    out
}

/// Render `PropertyText`/`OrderedProperties` diagnostics in reference
/// shape. Returns the error to fail with, or the warning blocks to
/// record on the unit (`RemovedFromProperty`, flex2 mode only).
fn prop_diagnostics(
    source: &Source,
    text: &str,
    parsed: &props::ParsedProperties,
) -> Result<Vec<String>, CompileError> {
    use props::{PropDiag, PropValue};
    let path = super::embed::display_path(source);
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut errors = 0usize;
    for diag in &parsed.diags {
        match diag {
            PropDiag::MalformedEncoding(string) => {
                blocks.push(super::report::pathless_error(&format!(
                    "The encoding for the given string is malformed: {string}"
                )));
                errors += 1;
            }
            PropDiag::TruncatedUnescape(len) => {
                blocks.push(super::report::pathless_error(&format!(
                    "Index {len} out of bounds for length {len}"
                )));
                errors += 1;
            }
            PropDiag::InvalidClassReference(line) => {
                blocks.push(super::report::generic(
                    &path,
                    i32::try_from(*line).unwrap_or(i32::MAX),
                    false,
                    "Invalid ClassReference directive in resource bundle.  \
                     It must contain a single String parameter.",
                    &lines,
                ));
                errors += 1;
            }
            PropDiag::RemovedFromProperty(bad, prop_line) => {
                warnings.push(format!(
                    "Warning: '{bad}' can not be contained in a property and \
                     was removed from '{prop_line}'"
                ));
            }
        }
    }
    // `AtEmbed.create` for properties embeds (`PropertyText.java:241-254`):
    // an unresolvable source logs `InvalidEmbed` twice (tokenize
    // `AtEmbed.java:492-493` + `create(...):263`), a missing source
    // parameter once. Resolvable embeds keep the verbatim-text gap.
    if !parsed
        .diags
        .iter()
        .any(|d| matches!(d, PropDiag::TruncatedUnescape(_)))
    {
        for entry in &parsed.entries {
            if let PropValue::Embed(raw) = &entry.value {
                match embed_source(raw) {
                    Some(src) if embed_source_resolves(source, &src) => {}
                    Some(_) => {
                        let block = super::report::generic(
                            &path,
                            i32::try_from(entry.line).unwrap_or(i32::MAX),
                            false,
                            &format!(
                                "Invalid Embed directive in stylesheet - can't \
                                 resolve source '{raw}'."
                            ),
                            &lines,
                        );
                        blocks.push(block.clone());
                        blocks.push(block);
                        errors += 2;
                    }
                    None => {
                        blocks.push(super::report::generic(
                            &path,
                            i32::try_from(entry.line).unwrap_or(i32::MAX),
                            false,
                            &format!(
                                "Invalid Embed directive in stylesheet - can't \
                                 resolve source '{raw}'."
                            ),
                            &lines,
                        ));
                        errors += 1;
                    }
                }
            }
        }
    }
    if errors > 0 {
        return Err(CompileError::ReportedDiagnostics {
            source: source.name.clone(),
            body: super::report::join_blocks(&blocks),
            errors,
        });
    }
    Ok(warnings)
}

/// Extract the `source` parameter (or a lone positional string) from
/// an `Embed(...)` directive value (`AtEmbed.createResolved` subset).
fn embed_source(raw: &str) -> Option<String> {
    let quoted = |text: &str, from: usize| -> Option<String> {
        let start = text[from..].find('"')? + from;
        let mut out = String::new();
        let mut chars = text[start + 1..].chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => out.push(chars.next()?),
                '"' => return Some(out),
                _ => out.push(c),
            }
        }
        None
    };
    if let Some(at) = raw.find("source") {
        let after = &raw[at + "source".len()..];
        if let Some(eq) = after.find('=') {
            return quoted(after, eq + 1);
        }
    }
    quoted(raw, raw.find('(')? + 1)
}

fn embed_source_resolves(source: &Source, src: &str) -> bool {
    let clean = src.split('#').next().unwrap_or(src);
    let target = std::path::Path::new(clean);
    if target.is_absolute() {
        return target.exists();
    }
    let base = source
        .file_path
        .as_deref()
        .unwrap_or(std::path::Path::new(&source.name));
    base.parent()
        .is_some_and(|dir| dir.join(target).exists())
        || target.exists()
}

impl SubCompiler for I18nAdapter {
    fn name(&self) -> &'static str {
        "i18n"
    }

    fn slot(&self) -> CompilerSlot {
        CompilerSlot::I18n
    }

    fn is_supported(&self, mime: &str) -> bool {
        mime == crate::mime::PROPERTIES
    }

    fn preprocess(&self, source: &Source) -> Result<(), CompileError> {
        source
            .load_text()
            .map(|_| ())
            .map_err(|message| fail(source, Stage::Preprocess, message))
    }

    fn parse1(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Parse1, message))?;
        let parsed = props::parse_properties_detailed(&text, self.flex2_compatible);
        let warnings = prop_diagnostics(source, &text, &parsed)?;
        unit.diagnostics.extend(warnings);
        let short = bundle_short_name(&source.name);
        // One definition per configured locale (mirrors the per-locale
        // class names `transform` generates from one source).
        for locale in &self.locales {
            unit.add_definition(bundle_class_name(locale, &short));
        }
        unit.add_resource_bundle(short);
        unit.context
            .set("i18n.entries", parsed.entries.len().to_string());
        Ok(())
    }

    fn parse2(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        source
            .load_text()
            .map(|_| unit.context.set("i18n.parse2", "ok"))
            .map_err(|message| fail(source, Stage::Parse2, message))
    }

    fn analyze(
        &self,
        source: &Source,
        pass: u8,
        unit: &mut CompilationUnit,
        symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        // Java `I18nCompiler.analyze2` transfers the ASC unit's
        // dependencies (`I18nCompiler.java:506-522`): harvest the
        // generated bundle program's referenced definitions the same
        // way `AscAdapter.analyze` does, so `ClassReference` imports
        // and the `ResourceBundle` superclass reach the link graph.
        if pass == 1 {
            let text = source
                .load_text()
                .map_err(|message| fail(source, Stage::Analyze1, message))?;
            let parsed = props::parse_properties_detailed(&text, self.flex2_compatible);
            let short = bundle_short_name(&source.name);
            let package = bundle_package(&source.name);
            let per_locale: Vec<(String, Vec<PropEntry>)> = self
                .locales
                .iter()
                .map(|locale| (locale.clone(), parsed.entries.clone()))
                .collect();
            let code = emit_bundle_source_typed(
                &package,
                &short,
                &per_locale,
                self.resource_hack,
                self.flex2_compatible,
            );
            if let Ok(program) = asc_frontend::parser::parse(&code) {
                let catalog = crate::resolve::SymbolCatalog::new(symbols);
                let mut resolver = asc_frontend::semantics::Resolver::new();
                resolver.add_source(&source.name, &program);
                for dep in resolver.referenced_definitions(Some(&catalog)) {
                    if !crate::resolve::is_wildcard_spec(&dep.qname) {
                        unit.add_dependency_kinded(dep.qname, dep.kind.code());
                    }
                }
            }
        }
        Ok(())
    }

    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Generate, message))?;
        let parsed = props::parse_properties_detailed(&text, self.flex2_compatible);
        let _ = prop_diagnostics(source, &text, &parsed)?;
        let short = bundle_short_name(&source.name);
        let package = bundle_package(&source.name);
        let per_locale: Vec<(String, Vec<PropEntry>)> = self
            .locales
            .iter()
            .map(|locale| (locale.clone(), parsed.entries.clone()))
            .collect();
        let code = emit_bundle_source_typed(
            &package,
            &short,
            &per_locale,
            self.resource_hack,
            self.flex2_compatible,
        );
        if let Some(config) = &self.keep_generated {
            // `FileUtils.writeClassToFile(generatedDir, packageName,
            // shortName + "_properties.as", code)`.
            let name = crate::codegen::generated_name(&package, &short, "_properties.as");
            let _ = crate::codegen::maybe_keep_generated(config, &name, false, &code);
        }
        let program = asc_frontend::parser::parse(&code)
            .map_err(|err| fail(source, Stage::Generate, err.to_string()))?;
        unit.generated_text = Some(code.clone());
        finish_generate_with(
            source,
            unit,
            &program,
            &code,
            crate::abc_emit::EmitOptions {
                keep_embed_metadata: self.keep_embed_metadata,
                ..Default::default()
            },
        )
    }

    fn postprocess(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        if unit.bytes.is_none() {
            return Err(fail(
                source,
                Stage::Postprocess,
                "no output bytes".to_string(),
            ));
        }
        Ok(())
    }
}
