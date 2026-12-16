#!/usr/bin/env python3
"""Regression tests for the hash-bound Java-parity allow-list.

Run with: python3 -m unittest discover -s scripts/tests -v
"""

import hashlib
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))

from parity_allowlist import (  # noqa: E402
    SDK_ROOT,
    load,
    mask_from_rules,
    mask_map,
    resolve_java,
    rule_matches,
    validate,
    validate_rules_with_hashes,
)


class AllowlistTest(unittest.TestCase):
    def setUp(self):
        self.entry = {
            "file": "crates/flex-media/src/java_hash.rs",
            "name": "java_abs",
            "hash": "abc123",
            "citation": "modules/compiler/src/java/flex2/compiler/mxml/rep/AtEmbed.java:395",
            "reason": "Math.abs(int) semantics",
        }
        self.current = [{
            "file": self.entry["file"], "name": self.entry["name"],
            "hash": self.entry["hash"],
        }]

    def test_load_skips_comments_and_blank_lines(self):
        target_dir = SDK_ROOT.parent / "target"
        target_dir.mkdir(exist_ok=True)
        with tempfile.NamedTemporaryFile(
            mode="w", suffix=".jsonl", dir=target_dir, delete=False, encoding="utf-8",
        ) as handle:
            handle.write("# comment\n\n" + __import__("json").dumps(self.entry) + "\n")
            path = pathlib.Path(handle.name)
        try:
            entries, errors = load(path)
            self.assertEqual(entries, [self.entry])
            self.assertEqual(errors, [])
        finally:
            path.unlink()

    def test_citation_resolution(self):
        ok, message = resolve_java(self.entry["citation"])
        self.assertTrue(ok, message)
        self.assertFalse(resolve_java("NoSuchFile.java:1")[0])
        self.assertFalse(resolve_java(self.entry["citation"].replace(":395", ":999999"))[0])

    def test_stale_entry_is_rejected(self):
        stale = dict(self.entry, hash="0" * 64)
        results = validate([self.entry, stale], self.current)
        self.assertEqual([row["status"] for row in results], ["ok", "stale"])
        self.assertEqual(mask_map(results), {
            (self.entry["file"], self.entry["hash"]): self.entry
        })

    def test_validate_accepts_body_shaped_rows(self):
        # source_functions rows carry "body", not "hash" (all_src rows
        # carry "hash"); validate must not KeyError on the body shape.
        body = "fn java_abs(x: i32) -> i32 { x }\n"
        entry = dict(self.entry, hash=hashlib.sha256(body.encode()).hexdigest())
        current = [{"file": entry["file"], "name": entry["name"], "body": body}]
        results = validate([entry], current)
        self.assertEqual([row["status"] for row in results], ["ok"])
        # Rows with neither hash nor body are skipped, not a crash;
        # the entry then reports stale (fail-loud).
        results = validate([entry], [{"file": entry["file"], "name": entry["name"]}])
        self.assertEqual([row["status"] for row in results], ["stale"])

    def test_rule_matches_accepts_both_row_shapes(self):
        # rule_matches needs a body; hash-only rows (all_src shape) must
        # not KeyError on "body", and body-shaped rows (source_functions
        # shape, no "hash") must match and retain a computed digest.
        rule = {
            "id": "test-rule", "citation": self.entry["citation"],
            "name_regex": "java_abs", "body_all": ["fn java_abs"],
            "verdicts": ["parity_only"], "expected_matches": 1,
            "expected_crates": ["flex-media"],
        }
        body = "fn java_abs(x: i32) -> i32 { x }\n"
        digest = hashlib.sha256(body.encode()).hexdigest()
        body_row = {
            "file": self.entry["file"], "line": 1, "name": "java_abs",
            "body": body,
        }
        self.assertTrue(rule_matches(body_row, rule))
        hash_row = {
            "file": self.entry["file"], "line": 1, "name": "java_abs",
            "hash": digest,
        }
        self.assertFalse(rule_matches(hash_row, rule))
        results = validate_rules_with_hashes([rule], [body_row, hash_row], {digest: "parity_only"})
        self.assertEqual([row["status"] for row in results], ["ok"])
        self.assertEqual(results[0]["hashes"], {digest})
        self.assertEqual(mask_from_rules(results), {
            (self.entry["file"], digest): {
                "id": "test-rule", "citation": self.entry["citation"],
            }
        })

    def test_invalid_entry_is_rejected(self):
        invalid = dict(self.entry, citation="not-a-citation")
        results = validate([invalid], self.current)
        self.assertEqual(results[0]["status"], "invalid")
        self.assertEqual(mask_map(results), {})


if __name__ == "__main__":
    unittest.main()
