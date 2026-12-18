#!/usr/bin/env python3
"""Unit tests for classify_java_structure helpers.

Run with: python3 -m unittest discover -s scripts/tests -v
"""

import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))

from classify_java_structure import (  # noqa: E402
    cost_label,
    is_util_name,
    payoff_key,
    risk_label,
    trait_impl_name,
    type_def_name,
)


class ParseTest(unittest.TestCase):
    def test_trait_impl(self):
        self.assertEqual(
            trait_impl_name("impl GraphTargetItem for FooItem {"),
            ("GraphTargetItem", "FooItem"),
        )
        self.assertEqual(
            trait_impl_name("impl<T> crate::x::Marker for Vec<T> {"),
            ("Marker", "Vec"),
        )

    def test_inherent_impl_rejected(self):
        self.assertIsNone(trait_impl_name("impl FooItem {"))

    def test_type_def(self):
        self.assertEqual(type_def_name("pub struct FooItem {"), "FooItem")
        self.assertEqual(type_def_name("enum Bar {"), "Bar")
        self.assertIsNone(type_def_name("impl FooItem {"))

    def test_util_names(self):
        for stem in ("helpers", "util", "GraphUtil", "StringHelpers", "FooManager"):
            self.assertTrue(is_util_name(stem), stem)
        for stem in ("utility", "helper_functions", "graph", "item_format"):
            self.assertFalse(is_util_name(stem), stem)


class LabelsTest(unittest.TestCase):
    def unit(self, kind="trait_many_impls", crates=("ffdec-lib",), files=200, metrics=None):
        return {"kind": kind, "name": "T", "crates": list(crates),
                "files": ["f"] * files, "lines_involved": 1000,
                "state": "", "metrics": metrics or {"trait_pub": 1}}

    def test_ffdec_risk_mentions_port_map(self):
        self.assertIn("port-map", risk_label(self.unit()))

    def test_cost_scales_with_files(self):
        self.assertEqual(cost_label(self.unit(files=200)), "L")
        self.assertEqual(cost_label(self.unit(files=20)), "M")
        self.assertEqual(cost_label(self.unit(files=2)), "S")

    def test_payoff_proposals_before_keep(self):
        keep = {"category": "keep_structure", "confidence": 0.99, "error": None,
                "lines_involved": 999999, "files": ["a"] * 500}
        prop = {"category": "enum_dispatch", "confidence": 0.5, "error": None,
                "lines_involved": 10, "files": ["a"]}
        self.assertLess(payoff_key(prop), payoff_key(keep))


if __name__ == "__main__":
    unittest.main()
