//! Setter dispatch (`ConfigurationBuffer.commitVariable`
//! invocation): branches by var group to the
//! path/scalar/state setter implementations.

use std::path::Path;

use super::{Committer, missing_argument, resolve_virtual_file};
use crate::swcdepends::config::commit::AVAILABLE_LOCALES_CSV;
use crate::swcdepends::config::{ConfigError, Value};

impl Committer<'_> {
    pub(super) fn dispatch(
        &mut self,
        var: &str,
        args: &[String],
        val: &Value,
    ) -> Result<(), ConfigError> {
        match var {
            "compiler.locale"
            | "compiler.library-path"
            | "compiler.external-library-path"
            | "compiler.include-libraries"
            | "compiler.source-path"
            | "compiler.theme"
            | "compiler.defaults-css-files"
            | "compiler.defaults-css-url"
            | "compiler.services"
            | "compiler.fonts.local-fonts-snapshot"
            | "compiler.namespaces.namespace" => self.dispatch_paths(var, args, val),
            "target-player"
            | "compiler.define"
            | "frames.frame"
            | "runtime-shared-library-path"
            | "static-link-runtime-shared-libraries"
            | "load-externs"
            | "tools-locale"
            | "compiler.minimum-supported-version"
            | "compiler.mxml.minimum-supported-version"
            | "compiler.mxml.compatibility-version"
            | "default-size"
            | "default-script-limits" => self.dispatch_scalars(var, args, val),
            _ => {
                self.dispatch_state(var, args);
                Ok(())
            }
        }
    }

    pub(super) fn dispatch_paths(
        &mut self,
        var: &str,
        args: &[String],
        val: &Value,
    ) -> Result<(), ConfigError> {
        match var {
            "compiler.locale" => {
                // cfgLocale: merge(newLocales, locales) prepends.
                let mut merged = args.to_vec();
                merged.extend(self.state.locales.iter().cloned());
                self.state.locales = merged;
            }
            "compiler.library-path" => {
                let f = self.expand_tokens(args, val, var)?;
                self.state.library_path.extend(f);
            }
            "compiler.external-library-path" => {
                let f = self.expand_tokens(args, val, var)?;
                self.state.external_library_path.extend(f);
            }
            "compiler.include-libraries" => {
                let f = self.expand_tokens(args, val, var)?;
                self.state.include_libraries.extend(f);
            }
            "compiler.source-path" => {
                let f = self.expand_tokens(args, val, var)?;
                for p in &f {
                    if !Path::new(p).is_dir() {
                        return Err(ConfigError::at(
                            &val.source,
                            val.line,
                            format!("'{p}' is not a directory"),
                        ));
                    }
                }
                self.state.source_path.extend(f);
            }
            "compiler.theme" => {
                for p in args {
                    let f = resolve_virtual_file(p, val.context.as_deref(), var, val)?;
                    self.state.theme_files.push(f);
                }
            }
            "compiler.defaults-css-files" => {
                for p in args {
                    let _ = resolve_virtual_file(p, val.context.as_deref(), var, val)?;
                }
            }
            "compiler.defaults-css-url"
            | "compiler.services"
            | "compiler.fonts.local-fonts-snapshot" => {
                let _ = resolve_virtual_file(&args[0], val.context.as_deref(), var, val)?;
            }
            "compiler.namespaces.namespace" => {
                if args.len() < 2 {
                    return Err(ConfigError::at(
                        &val.source,
                        val.line,
                        "the 'namespace' configuration variable requires at least one manifest file to be specified".to_string(),
                    ));
                }
                for manifest in &args[1..] {
                    let _ = resolve_virtual_file(manifest, val.context.as_deref(), var, val)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn dispatch_scalars(
        &mut self,
        var: &str,
        args: &[String],
        val: &Value,
    ) -> Result<(), ConfigError> {
        match var {
            "target-player" => {
                let (major, minor) = parse_version(&args[0], 9, i32::MAX, "target-player")?;
                self.state.target_player_major = major;
                self.state.target_player_minor = minor;
            }
            "compiler.define" => {
                let name = &args[0];
                let value = &args[1];
                let bad = match name.find("::") {
                    None => true,
                    // Java: ns_end == -1 || ns_end == 0 ||
                    // ns_end == length-2.
                    Some(idx) => idx == 0 || idx + 2 == name.len(),
                };
                if bad {
                    return Err(ConfigError::at(
                        &val.source,
                        val.line,
                        format!(
                            "configuration variable 'compiler.define' must be of the form 'NAMESPACE::name,value', got '{name} {value}'"
                        ),
                    ));
                }
            }
            "frames.frame" => {
                if args.len() < 2 {
                    return Err(ConfigError::at(
                        &val.source,
                        val.line,
                        "'frames.frame' must have a label and at least one classname specified"
                            .to_string(),
                    ));
                }
            }
            "runtime-shared-library-path" => self.cfg_rslp(args, val)?,
            "static-link-runtime-shared-libraries" => {
                self.state.static_link_rsl = args[0] == "true";
                self.state.static_link_source = Some(val.source.clone());
            }
            "load-externs" => {
                let f = &args[0];
                let resolved = resolve_virtual_file(f, val.context.as_deref(), var, val);
                let ok = resolved.is_ok_and(|path| {
                    std::fs::read_to_string(&path).is_ok_and(|t| t.trim_start().starts_with('<'))
                });
                if !ok {
                    return Err(ConfigError::at(
                        &val.source,
                        val.line,
                        format!(
                            "could not open '{f}' while processing configuration variable 'load-externs' "
                        ),
                    ));
                }
            }
            "tools-locale" => {
                if !locale_available(&args[0]) {
                    return Err(ConfigError::at(
                        &val.source,
                        val.line,
                        format!("the tools locale, '{var}', is not available."),
                    ));
                }
            }
            "compiler.minimum-supported-version" | "compiler.mxml.minimum-supported-version" => {
                let _ = parse_version(&args[0], 3, 4, "minimum-supported-version")?;
            }
            "compiler.mxml.compatibility-version" => {
                let _ = parse_version(&args[0], 3, 4, "compatibility-version")?;
            }
            "default-size" => {
                let w: i64 = args[0].parse().unwrap_or(0);
                let h: i64 = args[1].parse().unwrap_or(0);
                if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
                    return Err(ConfigError::at(
                        &val.source,
                        val.line,
                        format!("variable default-size specifies illegal dimensions '{w},{h}'"),
                    ));
                }
            }
            "default-script-limits" => {
                let a: i64 = args[0].parse().unwrap_or(0);
                let b: i64 = args[1].parse().unwrap_or(0);
                if a <= 0 || b <= 0 {
                    return Err(ConfigError::at(
                        &val.source,
                        val.line,
                        "'default-script-limits' must be greater than zero\"".to_string(),
                    ));
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn dispatch_state(&mut self, var: &str, args: &[String]) {
        match var {
            "output" => {
                self.state.output = Some(args[0].clone());
            }
            "dump-config" => {
                self.state.dump_config = Some(args[0].clone());
            }
            "file-specs" => {
                self.state.file_specs.extend(args.iter().cloned());
            }
            "warnings" => {
                self.state.warnings = args[0] == "true";
            }
            "compiler.keep-generated-actionscript" => {
                self.state.keep_generated_actionscript = args[0] == "true";
            }
            "compiler.keep-generated-signatures" => {
                self.state.keep_generated_signatures = args[0] == "true";
            }
            "compiler.signature-directory" => {
                self.state.signature_directory = Some(args[0].clone());
            }
            "dependency.show-external-classes" => {
                self.state.show_externs = args[0] == "true";
            }
            "dependency.show-types" => {
                self.state.show_types = args[0] == "true";
                if self.state.show_types {
                    self.state.show_externs = true;
                }
            }
            "dependency.types" => {
                self.state.desired_types.extend(args.iter().cloned());
            }
            "dependency.show-swcs" => {
                self.state.show_swcs.extend(args.iter().cloned());
            }
            "dependency.minimize-dependency-set" => {
                self.state.minimize = args[0] == "true";
            }
            _ => {}
        }
    }

    fn cfg_rslp(&mut self, urls: &[String], val: &Value) -> Result<(), ConfigError> {
        if urls.is_empty() {
            return Ok(());
        }
        if val.source == "command line" {
            self.state.set_override_static(false);
        }
        if self.state.static_link_rsl {
            return Ok(());
        }
        if urls.len() < 2 {
            return Err(missing_argument("rsl-url", val));
        }
        let swc = resolve_virtual_file(
            &urls[0],
            val.context.as_deref(),
            "runtime-shared-library-path",
            val,
        )?;
        for (i, u) in urls.iter().enumerate().skip(1) {
            if (i + 1) % 2 == 0 && u.is_empty() {
                return Err(missing_argument("rsl-url", val));
            }
        }
        self.state.rsl_swcs.push(swc);
        Ok(())
    }
}

fn locale_available(value: &str) -> bool {
    AVAILABLE_LOCALES_CSV.split(',').any(|l| l == value)
}

/// Version setters (`cfgTargetPlayer` family): dot-split,
/// `Integer.parseInt` per component (Java split discards
/// trailing empty segments), major must lie in `[min, max]`.
fn parse_version(
    s: &str,
    min_major: i32,
    max_major: i32,
    var: &str,
) -> Result<(i32, i32), ConfigError> {
    let bad = || ConfigError::no_source(format!("Invalid version specified, '{s}'"));
    let _ = var;
    let mut parts: Vec<&str> = s.split('.').collect();
    while parts.last().is_some_and(|p| p.is_empty()) {
        parts.pop();
    }
    if parts.is_empty() {
        return Err(bad());
    }
    let mut nums = [0i32; 2];
    for (i, part) in parts.iter().enumerate() {
        let Ok(n) = parse_java_int(part) else {
            return Err(bad());
        };
        if i == 0 {
            if n < min_major || n > max_major {
                return Err(bad());
            }
            nums[0] = n;
        } else {
            if n < 0 {
                return Err(bad());
            }
            if i == 1 {
                nums[1] = n;
            }
        }
    }
    Ok((nums[0], nums[1]))
}

fn parse_java_int(s: &str) -> Result<i32, ()> {
    if s.is_empty() {
        return Err(());
    }
    let (sign, rest) = match s.strip_prefix('-') {
        Some(r) => (-1i64, r),
        None => match s.strip_prefix('+') {
            Some(r) => (1i64, r),
            None => (1i64, s),
        },
    };
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return Err(());
    }
    let v: i64 = rest.parse().map_err(|_| ())?;
    let v = sign * v;
    i32::try_from(v).map_err(|_| ())
}
