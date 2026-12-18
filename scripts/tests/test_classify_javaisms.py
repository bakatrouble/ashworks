#!/usr/bin/env python3
"""Unit tests for classify_javaisms signal/assess helpers.

Run with: python3 -m unittest discover -s scripts/tests -v
"""

import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))

from classify_javaisms import (  # noqa: E402
    assess,
    count_params,
    crate_of,
    module_items,
    sample_evenly,
    signals,
)


def sig_of(name, body, snippet=None, pair_stems=()):
    return signals(name, body, snippet if snippet is not None else body, pair_stems)


class SignalsTest(unittest.TestCase):
    def test_downcast_counts_calls_not_as_any(self):
        body = "fn f(x: &dyn T) -> bool {\n    x.as_any().downcast_ref::<A>().is_some() && x.as_any().downcast_ref::<B>().is_some()\n}\n"
        self.assertEqual(sig_of("f", body)["downcast"], 2)

    def test_stringly_result_in_signature(self):
        body = "fn f() -> Result<i32, String> {\n    Ok(1)\n}\n"
        self.assertEqual(sig_of("f", body)["stringly_result"], 1)
        body_typed = "fn f() -> Result<i32, MyError> {\n    Ok(1)\n}\n"
        self.assertEqual(sig_of("f", body_typed)["stringly_result"], 0)

    def test_sentinel_minus_one(self):
        body = "fn f() -> i32 {\n    let mut ip: i32 = -1;\n    ip\n}\n"
        self.assertEqual(sig_of("f", body)["sentinel_minus1"], 1)

    def test_count_params_skips_self_and_generic_commas(self):
        sig = "fn f(&self, m: &HashMap<String, i32>, a: bool, b: bool, c: i32, d: i32, e: i32) -> bool"
        self.assertEqual(count_params(sig), (6, 2))

    def test_vec_pair_signature_split(self):
        body = "fn f(pairs: Vec<(String, i32)>) -> usize {\n    pairs.len()\n}\n"
        sig = sig_of("f", body)
        self.assertEqual(sig["vec_pair_signature"], 1)
        strong, _, candidate, _ = assess(sig)
        self.assertIn("vec_pair", strong)
        self.assertTrue(candidate)

    def test_trivial_getset_pair(self):
        body = "pub fn set_foo(&mut self, v: i32) {\n    self.foo = v;\n}\n"
        sig = sig_of("set_foo", body, pair_stems={"foo"})
        self.assertEqual(sig["getset_pair"], 1)
        body_logic = (
            "pub fn set_foo(&mut self, v: i32) {\n"
            "    if v > 0 {\n        self.foo = v;\n    }\n}\n"
        )
        sig2 = sig_of("set_foo", body_logic, pair_stems={"foo"})
        self.assertEqual(sig2["getset_pair"], 0)

    def test_clone_box_one_is_weak_only(self):
        body = "fn f(x: &dyn T) -> Box<dyn T> {\n    x.clone_box()\n}\n"
        strong, weak, candidate, _ = assess(sig_of("f", body))
        self.assertEqual(strong, [])
        self.assertIn("clone_box", weak)
        self.assertFalse(candidate)

    def test_clone_box_storm_is_strong(self):
        body = "fn f(x: &dyn T) {\n    x.clone_box();\n    x.clone_box();\n}\n"
        strong, _, candidate, _ = assess(sig_of("f", body))
        self.assertIn("clone_box", strong)
        self.assertTrue(candidate)

    def test_scanner_like_index_loop_demotion(self):
        body = (
            "fn f(b: &[u8]) {\n    let mut i = 0;\n"
            "    while i < b.len() {\n        i += 1;\n        i += 2;\n"
            "        i += 1;\n        i += 1;\n        let _ = b[i];\n    }\n}\n"
        )
        sig = sig_of("f", body)
        self.assertEqual(sig["index_scanner_like"], 1)
        strong, weak, _, _ = assess(sig)
        self.assertNotIn("index_loop", strong)
        self.assertIn("index_loop", weak)

    def test_java_doc_mention_recorded_not_triggering(self):
        body = "fn f() -> i32 {\n    1\n}\n"
        snippet = "/// Mirrors Java Foo.\n" + body
        sig = sig_of("f", body, snippet)
        self.assertEqual(sig["java_doc_mention"], 1)
        _, weak, candidate, _ = assess(sig)
        self.assertNotIn("java_doc_mention", weak)
        self.assertFalse(candidate)


class ModuleItemsTest(unittest.TestCase):
    def test_static_and_thread_local_outside_fns(self):
        lines = [
            "static LIMIT: usize = 3;\n",
            "thread_local! {\n",
            "    static CACHE: i32 = 0;\n",
            "}\n",
            "fn f() -> usize {\n",
            "    static INNER: usize = 1;\n",
            "    INNER\n",
            "}\n",
        ]
        fn_spans = [(5, 8)]
        items = module_items(lines, "crates/x/src/lib.rs", fn_spans)
        got = [(it["kind"], it["name"]) for it in items]
        self.assertEqual(got, [("static", "LIMIT"), ("thread_local", "CACHE")])


class MiscTest(unittest.TestCase):
    def test_crate_of(self):
        self.assertEqual(crate_of("crates/ffdec-lib/src/a.rs"), "ffdec-lib")
        self.assertEqual(crate_of("bin/flex-cli/src/main.rs"), "bin/flex-cli")

    def test_sample_evenly_endpoints_and_size(self):
        rows = list(range(3000))
        picked = sample_evenly(rows, 60)
        self.assertEqual(len(picked), 60)
        self.assertEqual(picked[0], 0)
        self.assertEqual(picked[-1], 2999)
        self.assertEqual(picked, sample_evenly(rows, 60))


if __name__ == "__main__":
    unittest.main()
