#!/usr/bin/env python3
"""Tests for mergeable-cluster detection in test_quality.

Run with: python3 -m unittest discover -s scripts/tests -v
"""

import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))

from test_quality import callees_of, mergeable_clusters  # noqa: E402


def fn(name, body, file="crates/x/tests/unit/t.rs", lines=None, asserts=1):
    return {
        "file": file, "line": 1, "name": name,
        "lines": lines if lines is not None else body.count("\n") + 1,
        "asserts": asserts, "body": body,
        "callees": callees_of(body),
    }


def members(clusters):
    return [sorted(c["members"]) for c in clusters]


class CalleesOfTest(unittest.TestCase):
    def test_free_calls_only(self):
        body = (
            "let v = parse_program(src);\n"
            "let w = foo::bar(v);\n"
            "v.method_call();\n"
            "assert_eq!(v.len(), 1);\n"
            "if ready { return; }\n"
            'let s = "not_a_call(x)";\n'
        )
        self.assertEqual(callees_of(body), {"parse_program", "bar"})


class MergeableClustersTest(unittest.TestCase):
    def test_band_pair_same_file_shared_callee(self):
        a = fn("a", "letone alpha beta gamma delta\ngetone(x);\nassert!(alpha);\n")
        b = fn("b", "letone alpha beta gamma epsilon\ngettwo(x);\nassert!(beta);\n"
                    "shared_entry(y);\n")
        # a/b share getone? no: give both a shared specific callee
        a["callees"].add("shared_entry")
        clusters = mergeable_clusters([a, b])
        # token Jaccard: {letone,alpha,beta,gamma,delta,getone,x,assert}
        # vs {letone,alpha,beta,gamma,epsilon,gettwo,x,assert,shared,entry,y}
        # inter={letone,alpha,beta,gamma,x,assert}=6 union=13 -> 0.46 in band
        self.assertEqual(members(clusters), [[0, 1]])
        self.assertEqual(clusters[0]["shared_callees"], ["shared_entry"])

    def test_duplicate_band_excluded(self):
        body = "alpha beta gamma delta\ngetone(x);\nassert!(alpha);\n"
        a, b = fn("a", body), fn("b", body)
        self.assertEqual(mergeable_clusters([a, b]), [])

    def test_cross_file_excluded(self):
        a = fn("a", "alpha beta gamma delta\ngetone(x);\nassert!(alpha);\n")
        b = fn("b", "alpha beta gamma epsilon\ngetone(x);\nassert!(beta);\n",
               file="crates/x/tests/unit/other.rs")
        self.assertEqual(mergeable_clusters([a, b]), [])

    def test_no_shared_callee_excluded(self):
        a = fn("a", "alpha beta gamma delta\ngetone(x);\nassert!(alpha);\n")
        b = fn("b", "alpha beta gamma epsilon\ngettwo(x);\nassert!(beta);\n")
        self.assertEqual(mergeable_clusters([a, b]), [])

    def test_generic_callee_excluded(self):
        # many filler tests make parse_all generic (> max(10, n//4))
        fillers = [fn(f"f{i}", f"unique{i} tokens here\nassert!(x);\n") for i in range(12)]
        for f in fillers:
            f["callees"] = {"parse_all"}
        a = fn("a", "alpha beta gamma delta\nparse_all(x);\nassert!(alpha);\n")
        b = fn("b", "alpha beta gamma epsilon\nparse_all(x);\nassert!(beta);\n")
        self.assertEqual(mergeable_clusters(fillers + [a, b]), [])

    def test_assert_free_and_length_ratio_excluded(self):
        a = fn("a", "alpha beta gamma delta\ngetone(x);\nassert!(alpha);\n", asserts=0)
        big = fn("b", "alpha beta gamma epsilon\ngetone(x);\nassert!(beta);\n" * 5, lines=40)
        small = fn("c", "alpha beta gamma delta\ngetone(x);\nassert!(alpha);\n", lines=3)
        self.assertEqual(mergeable_clusters([a, big]), [])     # a has no asserts
        self.assertEqual(mergeable_clusters([big, small]), [])  # 40 vs 3 > 3x


if __name__ == "__main__":
    unittest.main()
