//! `Mxmlc.processConfiguration` tail pieces:
//! `-load-config` file loading, the project-config probe,
//! and `ToolsConfiguration.validate` (deprecated-option
//! warning, AS3/ES combination, generated-dir creation,
//! `-dump-config`) plus the target-file check whose
//! `MustSpecifyTarget` the swcdepends root config eats.

use std::path::Path;

use crate::swcdepends::config::{
    Buffer, Committed, ConfigError, Value, peek_simple, resolve_virtual_file,
};
use crate::swcdepends::dump;

pub(crate) fn load_config_arg(
    buf: &mut Buffer,
    path: &str,
    cv: &Value,
    out: &mut dyn std::fmt::Write,
) -> Result<(), ConfigError> {
    // ConfigurationPathResolver.getVirtualFile(path, resolver, cv):
    // CannotOpen with the cv's var/source/line when unresolved.
    let resolved = resolve_virtual_file(path, cv.context.as_deref(), "load-config", cv)?;
    let canonical = resolved.clone();
    let parent = Path::new(&resolved)
        .parent()
        .map(|p| p.to_string_lossy().into_owned());
    let text = std::fs::read_to_string(&resolved)
        .map_err(|_| ConfigError::at(&cv.source, cv.line, format!("unable to open '{path}'")))?;
    crate::swcdepends::config::load_config_file(buf, &text, &canonical, parent.as_deref(), out)
}

pub(crate) fn read_resolved(
    path: &str,
    context: Option<&str>,
) -> Result<Option<(String, String, Option<String>)>, ()> {
    let candidate = if Path::new(path).is_absolute() {
        Path::new(path).to_path_buf()
    } else if let Some(ctx) = context {
        Path::new(ctx).join(path)
    } else {
        match std::env::current_dir() {
            Ok(cwd) => cwd.join(path),
            Err(_) => Path::new(path).to_path_buf(),
        }
    };
    if !candidate.exists() {
        return Ok(None);
    }
    let canonical = std::fs::canonicalize(&candidate)
        .unwrap_or(candidate.clone())
        .to_string_lossy()
        .into_owned();
    let parent = candidate.parent().map(|p| p.to_string_lossy().into_owned());
    let text = std::fs::read_to_string(&candidate).map_err(|_| ())?;
    Ok(Some((text, canonical, parent)))
}

pub(crate) fn project_config_path(buf: &Buffer) -> Option<String> {
    let vals = buf.var_values("file-specs")?;
    let last = vals.last()?;
    let val = last.args.last()?;
    let idx = val.rfind('.')?;
    Some(format!("{}-config.xml", &val[..idx]))
}

/// `ToolsConfiguration.validate` (deprecated-option warning,
/// AS3/ES combination, generated-dir creation, dump-config)
/// plus the `CommandLineConfiguration` target check with
/// `MustSpecifyTarget` eaten by `DependencyRootConfiguration`.
pub(crate) fn validate(
    buf: &Buffer,
    committed: &Committed,
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> Result<(), ConfigError> {
    if buf.has_var("compiler.fonts.flash-type") {
        let _ = writeln!(
            err,
            "Warning: 'compiler.fonts.flash-type' has been deprecated since 3.0. Please use 'compiler.fonts.advanced-anti-aliasing'."
        );
        let _ = writeln!(err);
    }
    let as3 = peek_simple(buf, "compiler.as3").is_ok_and(|v| v.eq_ignore_ascii_case("true"));
    let es = peek_simple(buf, "compiler.es").is_ok_and(|v| v.eq_ignore_ascii_case("true"));
    let strict = peek_simple(buf, "compiler.strict").is_ok_and(|v| v.eq_ignore_ascii_case("true"));
    if (as3 && es) || (!as3 && !es) {
        return Err(ConfigError::no_source(format!(
            "Invalid -as3 and -es combination. -as3={as3} and -es={es}. Either one of them can be 'true'."
        )));
    }
    if strict && es {
        let _ = writeln!(
            err,
            "Warning: -es=true and -strict=true. -strict is allowed, but may result in compiler errors for references to dynamic properties."
        );
        let _ = writeln!(err);
    }
    if committed.keep_generated_signatures {
        let dir = match &committed.signature_directory {
            None => create_output_directory(buf, committed, "generated-signatures"),
            Some(d) if !Path::new(d).is_absolute() => create_output_directory(buf, committed, d),
            Some(d) => d.clone(),
        };
        let _ = std::fs::create_dir_all(&dir);
    }
    if committed.keep_generated_actionscript {
        let dir = create_output_directory(buf, committed, "generated");
        let _ = std::fs::create_dir_all(&dir);
    }
    if let Some(dump_file) = &committed.dump_config {
        let _ = writeln!(out, "Writing configuration dump to {dump_file}");
        let text = dump::format_buffer(buf);
        std::fs::write(dump_file, text)
            .map_err(|_| ConfigError::no_source(format!("unable to open '{dump_file}'")))?;
    }
    // CommandLineConfiguration.validate target check.
    if let Some(target) = committed.file_specs.last() {
        let exists = {
            let p = Path::new(target);
            if p.is_absolute() {
                p.exists()
            } else {
                std::env::current_dir().is_ok_and(|cwd| cwd.join(p).exists())
            }
        };
        if !exists {
            return Err(ConfigError::no_source(format!("unable to open '{target}'")));
        }
    }
    Ok(())
}

fn create_output_directory(buf: &Buffer, committed: &Committed, directory: &str) -> String {
    // DEFAULT_OUTPUT_DIRECTORY_TOKEN token first.
    if let Some(parent) = buf.get_token("com.adobe.flex.default.output.directory") {
        return join_path(&parent, directory);
    }
    if let Some(output) = &committed.output {
        if let Some(parent) = Path::new(output).parent()
            && !parent.as_os_str().is_empty()
        {
            return join_path(&parent.to_string_lossy(), directory);
        }
        return directory.to_string();
    }
    if let Some(target) = committed.file_specs.last()
        && let Some(parent) = Path::new(target).parent()
        && !parent.as_os_str().is_empty()
    {
        return join_path(&parent.to_string_lossy(), directory);
    }
    directory.to_string()
}

fn join_path(parent: &str, child: &str) -> String {
    if parent.ends_with('/') {
        format!("{parent}{child}")
    } else {
        format!("{parent}/{child}")
    }
}
