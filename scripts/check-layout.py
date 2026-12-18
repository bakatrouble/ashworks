#!/usr/bin/env python3
"""Layout rules (bakasync style), checked over the repository.

1. No test module under src/: no `#[cfg(test)]` attribute in any src/ file.
   Unit tests live in crates/<name>/tests/unit/ (entry tests/unit/main.rs),
   integration tests in crates/<name>/tests/.
2. No folder whose only entry is a mod.rs.
3. No `foo.rs` beside a `foo/` folder: a folder with submodules is `foo/mod.rs`.
4. Soft cap of 400 lines per non-generated .rs file (generated files are
   named `*.generated.rs` or live under a `generated/` folder).
5. No compile-time-baked checkout paths (FLEX-262): no
   `env!("CARGO_MANIFEST_DIR")` and no `env!`/`option_env!` of
   `CARGO_BIN_EXE_<name>` in any .rs file. Cargo test/nextest set
   both variables at run time for test binaries; use the runtime
   lookup (`std::env::var`, see `golden_harness::corpus::manifest_dir`
   / `bin_exe` or the per-binary `manifest_dir()` test helper) so
   reflink-copied target dirs reuse binaries in new worktree paths.
6. No self-calling `manifest_dir`/`bin_exe` helper: the body of a
   helper with either name must not call itself (a mechanical
   env!-to-call replacement once turned pre-existing helpers into
   infinite recursion; test binaries then spin forever).

Paths in .layout-ignore are omitted from all checks. Entries are repo-relative
files or directories, one per line; blank lines and # comments are ignored.
Exit 0 when clean, 1 otherwise.
Run from anywhere: paths are repo-relative.
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
# "spike-libs-proto": throwaway non-workspace prototype under docs/ (it has its
# own [workspace] and is slated for deletion once the spike verdict lands), so
# the project layout caps do not apply to it.
SKIP_DIRS = {
    "target",
    "node_modules",
    ".git",
    "apache-flex-sdk-4.16.1-src",
    "spike-templates",
    "fuzz",
    "spike-libs-proto",
    # git-ignored local clone of vendored ruffle (main checkout only); not our code
    "vendor",
}
LINE_CAP = 400


def ignored_paths() -> set[pathlib.Path]:
    path = ROOT / ".layout-ignore"
    if not path.exists():
        return set()
    return {
        pathlib.Path(line)
        for raw in path.read_text().splitlines()
        if (line := raw.strip()) and not line.startswith("#")
    }


def ignored(path: pathlib.Path, paths: set[pathlib.Path]) -> bool:
    rel = path.relative_to(ROOT)
    return rel in paths or any(parent in paths for parent in rel.parents)


def rust_files():
    paths = ignored_paths()
    for path in ROOT.rglob("*.rs"):
        if SKIP_DIRS.intersection(path.relative_to(ROOT).parts):
            continue
        if ignored(path, paths):
            continue
        yield path


def is_generated(path: pathlib.Path) -> bool:
    return path.name.endswith(".generated.rs") or "generated" in path.parts


def cfg_test_in_src() -> list[str]:
    hits = []
    for path in rust_files():
        rel = path.relative_to(ROOT).parts
        if "src" not in rel:
            continue
        for number, line in enumerate(path.read_text().splitlines(), 1):
            if line.strip().startswith("#[cfg(test)]"):
                hits.append(f"{path.relative_to(ROOT)}:{number}")
    return hits


def mod_only_folders() -> list[str]:
    found = []
    paths = ignored_paths()
    for path in ROOT.rglob("mod.rs"):
        if SKIP_DIRS.intersection(path.relative_to(ROOT).parts):
            continue
        if ignored(path, paths):
            continue
        if len(list(path.parent.iterdir())) == 1:
            found.append(path.parent.relative_to(ROOT).as_posix())
    return sorted(found)


def file_beside_folder() -> list[str]:
    found = []
    for path in rust_files():
        if path.name in {"mod.rs", "lib.rs", "main.rs"}:
            continue
        if path.with_suffix("").is_dir():
            found.append(path.relative_to(ROOT).as_posix())
    return sorted(found)


BAKED_PATH_PATTERNS = (
    'env!("CARGO_MANIFEST_DIR")',
    'env!("CARGO_BIN_EXE_',
    'option_env!("CARGO_BIN_EXE_',
)


def baked_paths() -> list[str]:
    hits = []
    for path in rust_files():
        for number, line in enumerate(path.read_text().splitlines(), 1):
            if any(pattern in line for pattern in BAKED_PATH_PATTERNS):
                hits.append(f"{path.relative_to(ROOT)}:{number}")
    return hits


HELPERS = ("manifest_dir", "bin_exe")


def self_calling_helpers() -> list[str]:
    hits = []
    for path in rust_files():
        text = path.read_text()
        for match in re.finditer(r"fn (manifest_dir|bin_exe)\s*\(", text):
            name = match.group(1)
            start = text.find("{", match.end())
            if start < 0:
                continue
            depth = 0
            end = start
            while end < len(text):
                if text[end] == "{":
                    depth += 1
                elif text[end] == "}":
                    depth -= 1
                    if depth == 0:
                        break
                end += 1
            if re.search(rf"\b{name}\s*\(", text[start : end + 1]):
                line = text[: match.start()].count("\n") + 1
                hits.append(f"{path.relative_to(ROOT)}:{line}")
    return hits


def over_cap() -> list[str]:
    found = []
    for path in rust_files():
        if is_generated(path):
            continue
        count = len(path.read_text().splitlines())
        if count > LINE_CAP:
            found.append(f"{path.relative_to(ROOT)} ({count})")
    return sorted(found)


def main() -> int:
    checks = [
        ("#[cfg(test)] in src/ (move to tests/unit/)", cfg_test_in_src()),
        ("folder holding only mod.rs", mod_only_folders()),
        ("foo.rs beside foo/ (use foo/mod.rs)", file_beside_folder()),
        (f"non-generated .rs over {LINE_CAP} lines", over_cap()),
        (
            "compile-time-baked CARGO_MANIFEST_DIR/CARGO_BIN_EXE paths "
            "(use the runtime lookup, FLEX-262)",
            baked_paths(),
        ),
        (
            "self-calling manifest_dir/bin_exe helper (infinite recursion)",
            self_calling_helpers(),
        ),
    ]
    failed = False
    for title, hits in checks:
        if hits:
            failed = True
            print(f"FAIL {title}: {len(hits)}")
            for hit in hits[:40]:
                print(f"  {hit}")
            if len(hits) > 40:
                print(f"  ... and {len(hits) - 40} more")
        else:
            print(f"ok   {title}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
