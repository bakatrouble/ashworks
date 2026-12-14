#!/usr/bin/env python3
"""Regression tests for Rust lifetime/char-literal handling in brace_span.

Run with: python3 -m unittest discover -s scripts/tests -v
"""

import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))

from classify_byte_parity import ROOT, source_functions  # noqa: E402
from test_quality import brace_span, char_literal_end  # noqa: E402


class BraceSpanTest(unittest.TestCase):
    def test_char_literal(self):
        self.assertEqual(char_literal_end("let c = 'a';", 8), 10)
        self.assertIsNone(char_literal_end("let x: &'a str;", 9))

    def test_escaped_char_literals(self):
        for text, quote in (
            (r"let c = '\n';", 11),
            (r"let c = '\'';", 11),
            (r"let c = '\u{1f600}';", 18),
        ):
            with self.subTest(text=text):
                self.assertEqual(char_literal_end(text, text.index("'")), quote)

    def test_lifetime_signature_does_not_swallow_body(self):
        lines = [
            "fn first<'a>(x: &'a str) -> usize {\n",
            "    let c = 'a';\n",
            "    x.len() + c as usize\n",
            "}\n",
            "fn second() -> bool { true }\n",
        ]
        self.assertEqual(brace_span(lines, 0), 3)

    def test_static_lifetime_and_char_in_body(self):
        lines = [
            "fn run(x: &'static str) -> char {\n",
            "    let quote = '\'';\n",
            "    if x.is_empty() { quote } else { 'x' }\n",
            "}\n",
            "fn after() {}\n",
        ]
        self.assertEqual(brace_span(lines, 0), 3)

    def test_source_functions_enumerates_neighbours(self):
        target_dir = ROOT / "target"
        target_dir.mkdir(exist_ok=True)
        with tempfile.NamedTemporaryFile(
            mode="w", suffix=".rs", dir=target_dir, delete=False, encoding="utf-8",
        ) as handle:
            handle.write(
                "fn first<'a>(x: &'a str) -> usize {\n"
                "    let c = 'a';\n"
                "    x.len() + c as usize\n"
                "}\n"
                "fn second() -> bool { true }\n"
            )
            path = pathlib.Path(handle.name)
        try:
            fns = source_functions(path)
            self.assertEqual([fn["name"] for fn in fns], ["first", "second"])
            self.assertEqual(fns[0]["lines"], 4)
        finally:
            path.unlink()


if __name__ == "__main__":
    unittest.main()
