//! Archive persistence for the re-export path:
//! `SwcDynamicArchive.save` (Ant ZIP through `<path>.tmp`) and
//! `SwcDirectoryArchive.putFile` for exploded SWCs.

use std::io::Write as _;
use std::path::Path;

use flate2::Compression;
use flate2::write::DeflateEncoder;

use super::dostime::epoch_millis_to_dos;
use super::export::{ExportArchive, ExportError};

/// Persist the rendered catalog: ZIP rewrite through `<path>.tmp`
/// plus rename (`SwcDynamicArchive.save`), or loose `catalog.xml`
/// replacement for exploded SWCs (`SwcDirectoryArchive.putFile`).
///
/// `catalog_xml` is the already-rendered save output.
pub fn persist_export(
    location: &Path,
    archive: &ExportArchive,
    catalog_xml: &[u8],
    files: &[(String, i64)],
) -> Result<(), ExportError> {
    match archive {
        ExportArchive::Zip { entries, .. } => {
            let now = crate::write::dostime::now_epoch_millis();
            let mut zip_entries: Vec<(String, i64, Vec<u8>)> = Vec::with_capacity(files.len());
            for (name, mod_millis) in files {
                if name.as_str() == crate::archive::CATALOG_XML {
                    zip_entries.push((name.clone(), now, catalog_xml.to_vec()));
                } else {
                    let bytes = entries.get(name).cloned().unwrap_or_default();
                    zip_entries.push((name.clone(), *mod_millis, bytes));
                }
            }
            let tmp = format!("{}.tmp", location.to_string_lossy());
            persist_zip(&tmp, location, &zip_entries)
        }
        ExportArchive::Exploded { root, .. } => persist_exploded_catalog(root, catalog_xml),
    }
}

fn persist_exploded_catalog(root: &Path, catalog_xml: &[u8]) -> Result<(), ExportError> {
    let tmp = root.join("catalog.xml.tmp");
    let target = root.join(crate::archive::CATALOG_XML);
    let write = (|| -> std::io::Result<()> {
        std::fs::write(&tmp, catalog_xml)?;
        std::fs::rename(&tmp, &target)
    })();
    write.map_err(|e| ExportError::FileNotWritten {
        file: crate::archive::CATALOG_XML.to_string(),
        message: io_message(&e),
    })
}

fn persist_zip(
    tmp: &str,
    location: &Path,
    entries: &[(String, i64, Vec<u8>)],
) -> Result<(), ExportError> {
    let bytes = build_ant_zip(entries);
    let write = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(tmp)?;
        f.write_all(&bytes)?;
        drop(f);
        std::fs::rename(tmp, location)
    })();
    match write {
        Ok(()) => Ok(()),
        Err(e) => Err(ExportError::ZipSaveFailed(zip_save_stack_trace(tmp, &e))),
    }
}

/// The stack trace `SwcDynamicArchive.save` prints for the
/// tmp-open failure (the reachable IO fault on the digest path),
/// JDK-frame-for-frame as the reference prints it.
#[must_use]
pub fn zip_save_stack_trace(tmp_path: &str, err: &std::io::Error) -> String {
    format!(
        "java.io.FileNotFoundException: {tmp_path} ({})\n\
         \tat java.base/java.io.FileOutputStream.open0(Native Method)\n\
         \tat java.base/java.io.FileOutputStream.open(FileOutputStream.java:255)\n\
         \tat java.base/java.io.FileOutputStream.<init>(FileOutputStream.java:210)\n\
         \tat java.base/java.io.FileOutputStream.<init>(FileOutputStream.java:171)\n\
         \tat flex2.compiler.swc.SwcDynamicArchive.save(SwcDynamicArchive.java:143)\n\
         \tat flex2.compiler.swc.Swc.save(Swc.java:435)\n\
         \tat flex2.compiler.swc.SwcCache.export(SwcCache.java:149)\n\
         \tat flex2.tools.DigestTool.digestTool(DigestTool.java:136)\n\
         \tat flex2.tools.DigestTool.main(DigestTool.java:67)\n",
        io_message(err)
    )
}

fn io_message(err: &std::io::Error) -> String {
    let text = err.to_string();
    match text.rfind(" (os error ") {
        Some(idx) => text[..idx].to_string(),
        None => text,
    }
}

/// Ant `ZipOutputStream` framing: version-20 local headers with
/// zeroed crc/sizes, raw DEFLATE at the default level, signed
/// data descriptors, no extras, zero external attributes.
fn build_ant_zip(entries: &[(String, i64, Vec<u8>)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, mod_millis, bytes) in entries {
        let dos = epoch_millis_to_dos(*mod_millis);
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        let _ = encoder.write_all(bytes);
        let Ok(compressed) = encoder.finish() else {
            continue;
        };
        let crc = crc32fast::hash(bytes);
        let offset = u32::try_from(out.len()).unwrap_or(u32::MAX);
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&8u16.to_le_bytes());
        out.extend_from_slice(&8u16.to_le_bytes());
        out.extend_from_slice(&dos.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&u16::try_from(name.len()).unwrap_or(u16::MAX).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&compressed);
        out.extend_from_slice(&0x0807_4b50u32.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(
            &u32::try_from(compressed.len())
                .unwrap_or(u32::MAX)
                .to_le_bytes(),
        );
        out.extend_from_slice(&u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_le_bytes());
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&8u16.to_le_bytes());
        central.extend_from_slice(&8u16.to_le_bytes());
        central.extend_from_slice(&dos.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(
            &u32::try_from(compressed.len())
                .unwrap_or(u32::MAX)
                .to_le_bytes(),
        );
        central.extend_from_slice(&u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_le_bytes());
        central.extend_from_slice(&u16::try_from(name.len()).unwrap_or(u16::MAX).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let cd_offset = u32::try_from(out.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    let count = u16::try_from(entries.len()).unwrap_or(u16::MAX);
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(
        &u32::try_from(central.len())
            .unwrap_or(u32::MAX)
            .to_le_bytes(),
    );
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}
