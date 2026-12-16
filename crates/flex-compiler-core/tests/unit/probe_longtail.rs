//! Java-derived `VirtualFile` semantics (longtail probe
//! adaptation for `io-probe`).
//!
//! Java references (`modules/compiler/src/java/flex2/compiler/io/`):
//! - `DeletedFile.java`: name only; `size() == 0`,
//!   `getInputStream() == null`, `getLastModified() == -1`,
//!   `getURL()`/`getParent()`/`resolve()` null, `equals` by name.
//! - `InMemoryFile.java`: byte/string ctors store name, mime, and
//!   last-modified; `size()` is the byte length; stream ctors
//!   read the stream eagerly (`FileUtils.toByteArray`);
//!   `getURL()` is `"memory://" + name`.
//! - `NetworkFile.java`: name is the URL's file tail; `equals`
//!   by name; `toByteArray()` unsupported.
//! - `VirtualZipFile.java`: name is `<zip path>$<entry>`,
//!   `getURL()` is `jar:file://` with `$` → `!/`, `equals` by name.
//!
//! The Rust port has no `VirtualFile` types: `Source::inline`
//! (in-memory), `Source::file` (on-disk path), and the flex-swc
//! archive/context entry tables are the analogues. Matched arms
//! are asserted here; the missing surface (URL/resolve/close
//! semantics, name-based equality, the `$` joined name) is
//! recorded in `docs/workflow/probe-adaptation.md`. Size and
//! inline-first loading basics are already covered by
//! `source_identity.rs`.

use std::path::PathBuf;

use flex_compiler_core::{Source, mime};

fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("flex_core_longtail_{}_{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

#[test]
fn missing_file_source_behaves_like_deleted_file() {
    // DeletedFile arms that have a Rust analogue: the name is
    // carried verbatim, size reads 0 with no backing bytes, and
    // there is no text to load. (Java returns a null stream and
    // lastModified -1; Rust errors from load_text and has no
    // last-modified field — recorded gap.)
    let dir = scratch("deleted");
    let missing = dir.join("deleted.as");
    let source = Source::file(missing.clone(), mime::AS);
    assert_eq!(source.name, missing.to_string_lossy());
    assert_eq!(source.size(), 0, "DeletedFile.size() == 0");
    let err = source.load_text().expect_err("no backing bytes to read");
    assert!(err.contains("cannot read"), "got: {err}");
    assert!(err.contains("deleted.as"), "error names the file: {err}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn inline_source_matches_inmemory_file_ctor_fields() {
    // InMemoryFile(byte[], name, mimeType, lastModified) probe
    // arm: name/mime carried, size is the stored byte length,
    // and the bytes are the text that loads back. (The stream
    // ctors, `memory://` URL, resolve-null, and close-nulling
    // arms have no Rust analogue — recorded gap.)
    let source = Source::inline("mem.as", "text/plain", "hello in-memory");
    assert_eq!(source.name, "mem.as");
    assert_eq!(source.mime, "text/plain");
    assert_eq!(source.size(), 15, "stored bytes: 'hello in-memory'");
    assert_eq!(source.load_text().expect("inline text"), "hello in-memory");
}
