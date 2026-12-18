//! Folder-package inventory walks, split out of
//! `package` for the line cap: the case-insensitive
//! folder fallback and the canonical-order tree walk.

use std::path::{Component, Path};

use crate::error::XflError;
use crate::package::PackageEntry;

/// Case-insensitive fallback for folder packages: the same
/// shared rule as the zip backend — the lexicographically
/// smallest entry name (full relative path, `/`-joined) that is
/// ASCII-folded-equal to the requested name. Searching the full
/// inventory (rather than descending per component) is what
/// makes the two backends choose identical winners when entries
/// differ only by case at several components: a per-component
/// exact step can descend into a different tree than the
/// full-name smallest. `None` on any miss.
pub(super) fn read_folder_folded(root: &Path, rel: &Path) -> Option<Vec<u8>> {
    let mut want = String::new();
    for component in rel.components() {
        match component {
            Component::Normal(part) => {
                if !want.is_empty() {
                    want.push('/');
                }
                want.push_str(&part.to_string_lossy());
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    let mut entries = Vec::new();
    walk_folder(root, root, &mut entries).ok()?;
    let candidate = entries
        .iter()
        .map(|e| e.name.as_str())
        .filter(|name| name.eq_ignore_ascii_case(&want))
        .min()?;
    std::fs::read(root.join(candidate)).ok()
}

pub(super) fn walk_folder(
    root: &Path,
    dir: &Path,
    out: &mut Vec<PackageEntry>,
) -> Result<(), XflError> {
    // Iterative (explicit stack): directory depth is bounded by
    // PATH_MAX in practice, but the recursive form had no cap.
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        // Canonical order: `readdir` sequence is
        // filesystem dependent.
        let mut entries: Vec<_> = std::fs::read_dir(&dir)?.collect::<Result<Vec<_>, _>>()?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let name = match path.strip_prefix(root) {
                    Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
                    Err(_) => path.to_string_lossy().into_owned(),
                };
                out.push(PackageEntry {
                    name,
                    size: entry.metadata()?.len(),
                });
            }
        }
    }
    Ok(())
}
