//! Embed source resolution chains (`AtEmbed.resolveSource`,
//! `AbstractTranscoder.resolveSource`), exercised through the public
//! `check_embed` entry points on synthetic files.
//!
//! Java map:
//! * `flex2/compiler/mxml/rep/AtEmbed.java:430-465` — leading-slash
//!   sources resolve against the source path root first, then the
//!   `SourcePath` (owner) directories; other sources resolve against
//!   the owning file, with `Source.resolve` as fallback.
//! * `flex2/compiler/media/AbstractTranscoder.java:174-197` — a
//!   `_resolvedSource` cache hit short-circuits re-resolution; a cache
//!   miss falls through to the `source` argument.
//! * `AbstractTranscoder.java:156-172` (`resolve`) — a `file:` prefix
//!   is stripped before the chain runs.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use flex_media::{
    EmbedMeta, EmbedResolveContext, check_embed, check_embed_with_context, path_root_for,
};

/// Temp dir with a unique name per test; removed on drop.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "flex-media-embed-resolve-{}-{}",
            std::process::id(),
            n
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn write(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(rel);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdirs");
        std::fs::write(&path, bytes).expect("write file");
        path
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 1x1 transparent PNG (decodes under the `image` crate).
const PNG_1X1: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

fn png_meta(args: Vec<(String, String)>) -> EmbedMeta {
    let mut args = args;
    args.push(("mimeType".to_string(), "image/png".to_string()));
    EmbedMeta {
        line: 1,
        col: 1,
        args,
        positional: Vec::new(),
    }
}

fn messages(diags: Vec<flex_media::EmbedDiag>) -> Vec<String> {
    diags.into_iter().map(|d| d.message).collect()
}

/// `AbstractTranscoder.resolve` strips a `file:` prefix
/// (`AbstractTranscoder.java:159-160`).
#[test]
fn file_prefix_is_stripped_before_resolve() {
    let dir = Dir::new();
    let png = dir.write("img.png", PNG_1X1);
    let source = format!("file:{}", png.display());
    let meta = png_meta(vec![("source".to_string(), source)]);
    let diags = check_embed(&dir.0, &meta, &|_| false);
    assert!(
        messages(diags).is_empty(),
        "file:-prefixed absolute source resolves"
    );
}

/// `AbstractTranscoder.resolveSource` (`:174-197`): a `_resolvedSource`
/// that names an existing file short-circuits a `source` that does not
/// resolve on its own (the FlexInit recompile case, `EmbedUtil`).
#[test]
fn resolved_source_shortcut_skips_unresolvable_source() {
    let dir = Dir::new();
    let resolved = dir.write("real.png", PNG_1X1);
    let meta = png_meta(vec![
        ("source".to_string(), "missing.png".to_string()),
        (
            "_resolvedSource".to_string(),
            resolved.to_string_lossy().into_owned(),
        ),
    ]);
    let diags = check_embed(&dir.0, &meta, &|_| false);
    assert!(
        messages(diags).is_empty(),
        "_resolvedSource shortcut resolves the embed"
    );
}

/// A `_resolvedSource` naming nothing on disk is a cache miss and
/// falls through to the plain `source` resolution
/// (`AbstractTranscoder.java:184-194`).
#[test]
fn resolved_source_miss_falls_through_to_source() {
    let dir = Dir::new();
    dir.write("img.png", PNG_1X1);
    let meta = png_meta(vec![
        ("source".to_string(), "img.png".to_string()),
        (
            "_resolvedSource".to_string(),
            "/nonexistent/deeper/missing.png".to_string(),
        ),
    ]);
    let diags = check_embed(&dir.0, &meta, &|_| false);
    assert!(
        messages(diags).is_empty(),
        "relative source still resolves after shortcut miss"
    );
}

/// `AtEmbed.resolveSource` (`:436-449`): a leading-slash source tries
/// the path root, then each source-path directory; without that
/// context the same source fails to resolve.
#[test]
fn leading_slash_searches_path_root_then_source_dirs() {
    let dir = Dir::new();
    let root = dir.write("root/img.png", PNG_1X1);
    let _ = root;
    let meta = png_meta(vec![("source".to_string(), "/img.png".to_string())]);
    let default_diags = check_embed(&dir.0, &meta, &|_| false);
    assert!(
        default_diags
            .iter()
            .any(|d| d.message.contains("unable to resolve '/img.png'")),
        "no path root or source dirs: unresolved, got {:?}",
        messages(default_diags)
    );
    let root_dir = dir.0.join("root");
    let ctx = EmbedResolveContext {
        base_dir: &dir.0,
        path_root: Some(&root_dir),
        source_path_dirs: &[],
        resolved_paths: &std::collections::HashMap::new(),
    };
    let diags = check_embed_with_context(&ctx, &meta, &|_| false);
    assert!(
        messages(diags).is_empty(),
        "path root resolves the leading-slash source"
    );
    // Source-path directory fallback (owner `SinglePathResolver`).
    let sp_dir = dir.0.join("sp");
    dir.write("sp/only.png", PNG_1X1);
    let meta2 = png_meta(vec![("source".to_string(), "/only.png".to_string())]);
    let ctx2 = EmbedResolveContext {
        base_dir: Path::new("unused"),
        path_root: None,
        source_path_dirs: &[sp_dir],
        resolved_paths: &std::collections::HashMap::new(),
    };
    let diags = check_embed_with_context(&ctx2, &meta2, &|_| false);
    assert!(
        messages(diags).is_empty(),
        "source-path dirs resolve the leading-slash source"
    );
}

/// Lexical path of `target` relative to `from_dir` (both absolute).
fn relative_source(from_dir: &Path, target: &Path) -> String {
    let from: Vec<_> = from_dir.components().collect();
    let to: Vec<_> = target.components().collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut rel = PathBuf::new();
    for _ in common..from.len() {
        rel.push("..");
    }
    for comp in &to[common..] {
        rel.push(comp.as_os_str());
    }
    rel.to_string_lossy().into_owned()
}

/// A bare source name has an empty parent (`EmbedMain.as` → `""`, as
/// `mxmlc-cli`'s `unit_embeds` passes), so an empty base must resolve
/// a relative source against the current directory instead of
/// skipping the owner resolver. The source names the temp PNG by a
/// path relative to the test CWD, so the test needs no CWD mutation.
#[test]
fn empty_base_resolves_relative_source_against_cwd() {
    let dir = Dir::new();
    let png = dir.write("img.png", PNG_1X1);
    let cwd = std::env::current_dir().expect("cwd");
    let png = if png.is_absolute() {
        png
    } else {
        cwd.join(&png)
    };
    let source = relative_source(&cwd, &png);
    let meta = png_meta(vec![("source".to_string(), source)]);
    let diags = check_embed(Path::new(""), &meta, &|_| false);
    assert!(
        messages(diags).is_empty(),
        "empty base resolves the relative source against CWD"
    );
    let missing = png_meta(vec![(
        "source".to_string(),
        "flex-media-embed-resolve-missing.png".to_string(),
    )]);
    let diags = check_embed(Path::new(""), &missing, &|_| false);
    assert!(
        diags
            .iter()
            .any(|d| d.message.contains("unable to resolve")),
        "missing relative source stays unresolved with an empty base"
    );
}

/// `Source.getPathRoot()`: the first source-path entry containing
/// the file wins; `None` when no entry contains it.
#[test]
fn path_root_for_picks_first_containing_entry() {
    let dir = Dir::new();
    let file = dir.write("a/b/Skin.as", b"package {}");
    let dirs = vec![dir.0.clone(), dir.0.join("a")];
    assert_eq!(path_root_for(&file, &dirs), Some(dir.0.clone()));
    let dirs_rev = vec![dir.0.join("a"), dir.0.clone()];
    assert_eq!(path_root_for(&file, &dirs_rev), Some(dir.0.join("a")));
    assert_eq!(
        path_root_for(&std::env::temp_dir().join("elsewhere-xyz.as"), &dirs),
        None
    );
    assert_eq!(path_root_for(&file, &[]), None);
}

/// `cm-i-bad-attr-00` shape through the embed-check path: the
/// unsupported-attribute diagnostic names the Rust kind, not a
/// Java transcoder class.
#[test]
fn bad_attribute_names_the_rust_kind() {
    let dir = Dir::new();
    let meta = png_meta(vec![
        ("source".to_string(), "a.png".to_string()),
        ("bogusAttr".to_string(), "1".to_string()),
    ]);
    let diags = check_embed(&dir.0, &meta, &|_| false);
    assert_eq!(diags.len(), 2, "{diags:?}");
    assert_eq!(
        diags[0].message,
        "transcoding parameter 'bogusAttr' is not supported by 'LosslessImage'"
    );
    assert_eq!(diags[1].message, "Unable to transcode a.png.");
}

/// A network source never resolves to a local file
/// (`AbstractTranscoder.java:167-170`, `NetworkTranscodingSource`):
/// the embed reports the same unable-to-resolve diagnostic.
#[test]
fn network_source_is_unable_to_resolve() {
    let dir = Dir::new();
    let meta = png_meta(vec![(
        "source".to_string(),
        "http://example.invalid/img.png".to_string(),
    )]);
    let diags = check_embed(&dir.0, &meta, &|_| false);
    assert!(
        messages(diags)
            .iter()
            .any(|m| m.contains("unable to resolve 'http://example.invalid/img.png'")),
        "network source reports unable-to-resolve"
    );
}
