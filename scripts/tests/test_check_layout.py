"""Tests for layout-check ignore entries."""

import importlib.util
import pathlib
import tempfile
import unittest


SCRIPT = pathlib.Path(__file__).resolve().parents[1] / "check-layout.py"
SPEC = importlib.util.spec_from_file_location("check_layout", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
layout = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(layout)


class IgnoreTests(unittest.TestCase):
    def test_file_and_directory_entries_apply_to_all_checks(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            source = root / "crate" / "src"
            source.mkdir(parents=True)
            ignored_file = source / "ignored.rs"
            ignored_file.write_text("#[cfg(test)]\n" + "\n" * 401)
            visible_file = source / "visible.rs"
            visible_file.write_text("#[cfg(test)]\n" + "\n" * 401)
            ignored_dir = source / "generated"
            ignored_dir.mkdir()
            (ignored_dir / "mod.rs").write_text("")
            (root / ".layout-ignore").write_text(
                "# comment\n\ncrate/src/ignored.rs\ncrate/src/generated\n"
            )
            previous = layout.ROOT
            layout.ROOT = root
            self.addCleanup(setattr, layout, "ROOT", previous)

            self.assertEqual(layout.cfg_test_in_src(), ["crate/src/visible.rs:1"])
            self.assertEqual(layout.over_cap(), ["crate/src/visible.rs (402)"])
            self.assertEqual(layout.mod_only_folders(), [])

    def test_missing_ignore_file_leaves_files_visible(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            source = root / "src"
            source.mkdir()
            (source / "file.rs").write_text("#[cfg(test)]\n")
            previous = layout.ROOT
            layout.ROOT = root
            self.addCleanup(setattr, layout, "ROOT", previous)
            self.assertEqual(layout.cfg_test_in_src(), ["src/file.rs:1"])


if __name__ == "__main__":
    unittest.main()
