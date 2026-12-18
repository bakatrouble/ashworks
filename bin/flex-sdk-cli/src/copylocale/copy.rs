//! `CopyLocale.copyPropertiesFiles` + `copyDirectory`
//! (`CopyLocale.java:167-238`).

use std::io::{Read as _, Write as _};

use crate::copylocale::paths::{
    file_name, is_directory, java_join, list_names, substring_from_utf16, utf16_len,
};

/// Failure modes of the copy phase. `Io` is caught by the
/// Java tool (`Error: Can't copy .properties files`) and
/// compilation continues; the NPE variants abort the run
/// with a JVM stack trace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyFail {
    /// `fromSrcDir.listFiles()` returned null (src locale
    /// dir exists but cannot be listed, e.g. it is a file).
    PropertiesList,
    /// `fromDir.list()` returned null at recursion `depth`
    /// (0 = the top-level call from `copyPropertiesFiles`).
    ChildrenList(usize),
    Io,
}

/// Copy one project's `.properties` tree, returning its
/// bundle names in listing order.
pub fn copy_properties_files(
    sdk_dir: &str,
    project: &str,
    src_locale: &str,
    dst_locale: &str,
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> Result<Vec<String>, CopyFail> {
    let bundles_dir = java_join(
        &java_join(&java_join(sdk_dir, "frameworks/projects"), project),
        "bundles",
    );
    let from_dir = java_join(&bundles_dir, src_locale);
    let entries = list_names(&from_dir).ok_or(CopyFail::PropertiesList)?;
    let mut bundle_names: Vec<String> = Vec::new();
    for name in &entries {
        if name.ends_with(".properties") {
            let units: Vec<char> = name.chars().collect();
            let keep = units.len().saturating_sub(11);
            bundle_names.push(units[..keep].iter().collect());
        }
    }

    let to_dir = java_join(&bundles_dir, dst_locale);
    let len = utf16_len(sdk_dir) + 1;
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "Copying files from {}",
        substring_from_utf16(&from_dir, len)
    );
    let _ = writeln!(
        out,
        "                to {}:",
        substring_from_utf16(&to_dir, len)
    );
    let _ = writeln!(out);

    match copy_directory(&from_dir, &to_dir, 0, out) {
        Ok(()) => {}
        Err(CopyFail::Io) => {
            let _ = writeln!(err, "Error: Can't copy .properties files");
        }
        Err(other) => return Err(other),
    }
    Ok(bundle_names)
}

fn copy_directory(
    from_dir: &str,
    to_dir: &str,
    depth: usize,
    out: &mut dyn std::fmt::Write,
) -> Result<(), CopyFail> {
    if is_directory(from_dir) {
        // Java mkdirs(): failure is silently ignored here;
        // the first file copy surfaces it as IOException.
        let _ = std::fs::create_dir_all(to_dir);
        let children = list_names(from_dir).ok_or(CopyFail::ChildrenList(depth))?;
        for child in &children {
            copy_directory(
                &java_join(from_dir, child),
                &java_join(to_dir, child),
                depth + 1,
                out,
            )?;
        }
        Ok(())
    } else {
        let _ = writeln!(out, "{}", file_name(from_dir));
        let mut input = std::fs::File::open(from_dir).map_err(|_| CopyFail::Io)?;
        let mut output = std::fs::File::create(to_dir).map_err(|_| CopyFail::Io)?;
        let mut buffer = vec![0u8; 32768];
        loop {
            let length = input.read(&mut buffer).map_err(|_| CopyFail::Io)?;
            if length == 0 {
                break;
            }
            output
                .write_all(&buffer[..length])
                .map_err(|_| CopyFail::Io)?;
        }
        Ok(())
    }
}
