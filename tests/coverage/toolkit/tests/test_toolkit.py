"""Unit tests for the reachability-guided coverage toolkit."""
from __future__ import annotations

import json
import pathlib
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tests/coverage"))

from toolkit import common, guided, inventory, matrix, mutate, reachability  # noqa: E402


class ReachabilityGapsTest(unittest.TestCase):
    def _fixture(self, tmp: pathlib.Path):
        reach = tmp / "reach.tsv"
        reach.write_text(
            "owner\tname\tdesc\treachable\thas_code\tlines\tdepth\n"
            "flex2/compiler/config/Foo\tm1\t()V\t1\t1\t1,2\t1\n"
            "flex2/compiler/config/Foo\tm2\t()V\t1\t1\t3,4\t2\n"
            "flex2/tools/oem/Bar\toem\t()V\t1\t1\t9\t1\n"
        )
        xml = tmp / "jacoco.xml"
        xml.write_text(
            '<report><package name="flex2/compiler/config">'
            '<class name="flex2/compiler/config/Foo" sourcefilename="Foo.java"/>'
            '<sourcefile name="Foo.java">'
            '<line nr="1" mi="0" ci="4" mb="1" cb="0"/>'
            '<line nr="2" mi="5" ci="0" mb="2" cb="0"/>'
            '<line nr="3" mi="0" ci="2" mb="0" cb="1"/>'
            '<line nr="4" mi="3" ci="0" mb="0" cb="0"/>'
            '</sourcefile></package>'
            '<package name="flex2/tools/oem">'
            '<class name="flex2/tools/oem/Bar" sourcefilename="Bar.java"/>'
            '<sourcefile name="Bar.java"><line nr="9" mi="0" ci="1" mb="0" cb="0"/></sourcefile>'
            '</package></report>'
        )
        excl = tmp / "excl.jsonl"
        excl.write_text(json.dumps({"owner": "flex2/compiler/config/Foo", "name": "m1",
                                    "desc": "()V", "lines": [2], "reason": "dead",
                                    "citation": "Foo.java:2"}) + "\n")
        return reach, xml, excl

    def test_branch_cost_exclusions_and_scope(self):
        with tempfile.TemporaryDirectory() as d:
            tmp = pathlib.Path(d)
            reach, xml, excl = self._fixture(tmp)
            summary = reachability.build_gaps(reach, xml, tmp / "out", excl)
            self.assertEqual(summary["reachable_lines"], 3)
            self.assertEqual(summary["covered_reachable_lines"], 2)
            self.assertEqual(summary["missed_reachable_lines"], 1)
            self.assertEqual(summary["reachable_coverage_pct"], 66.67)
            self.assertEqual(summary["reachable_branches_missed"], 1)
            self.assertTrue((tmp / "out/missed-reachable.tsv").is_file())
            self.assertTrue((tmp / "out/missed-files.tsv").is_file())
            rows = (tmp / "out/missed-reachable.tsv").read_text().splitlines()
            self.assertEqual(len(rows), 3)  # header + two gap methods, excluded line removed
            self.assertTrue(any("\tm1\t" in row for row in rows[1:]))
            self.assertTrue(any("flex2/compiler/config/Foo\tm2\t" in row for row in rows[1:]))
            self.assertNotIn("oem", "\n".join(rows))

    def test_delta_comparison(self):
        with tempfile.TemporaryDirectory() as d:
            tmp = pathlib.Path(d)
            reach, xml, excl = self._fixture(tmp)
            reachability.build_gaps(reach, xml, tmp / "out", excl)
            summary = reachability.build_gaps(reach, xml, tmp / "out2", excl,
                                              tmp / "out/summary.json")
            self.assertIn("delta", summary)
            self.assertEqual(summary["delta"]["covered_reachable_lines"], 0)

    def test_trigger_class_and_cost(self):
        label, cost = common.trigger_class("flex2/compiler/common/FontsConfiguration", 1)
        self.assertEqual(label, "direct-config")
        self.assertEqual(cost, 2)
        label2, cost2 = common.trigger_class("flash/swf/TagDecoder", 1)
        self.assertEqual(label2, "asset")
        self.assertEqual(cost2, 4)
        label3, cost3 = common.trigger_class("x/Y", -1)
        self.assertEqual(label3, "multi-stage")
        self.assertEqual(cost3, 4)


class GuidedHelpersTest(unittest.TestCase):
    def test_delta_detects_lines_and_branch_increases(self):
        old = {("p", "F.java", 1): (1, 0), ("p", "F.java", 2): (0, 0)}
        new = {("p", "F.java", 1): (1, 2), ("p", "F.java", 2): (1, 1)}
        lines, branches = guided._delta(old, new)
        self.assertEqual(lines, [("p", "F.java", 2)])
        self.assertEqual(branches, 3)

    def test_copy_case_inputs_skips_expectations(self):
        with tempfile.TemporaryDirectory() as d:
            tmp = pathlib.Path(d)
            src = tmp / "src"; dst = tmp / "dst"
            src.mkdir()
            (src / "case.json").write_text('{"id":"x","main":"Hello.as","extra_args":[]}')
            (src / "Hello.as").write_text("package {}")
            (src / "expect.json").write_text("{}")
            common.copy_case_inputs(src, dst)
            self.assertTrue((dst / "Hello.as").is_file())
            self.assertTrue((dst / "case.json").is_file())
            self.assertFalse((dst / "expect.json").exists())


class MutationAndMatrixTest(unittest.TestCase):
    def test_mutation_is_deterministic(self):
        with tempfile.TemporaryDirectory() as d:
            tmp = pathlib.Path(d)
            src = tmp / "cases/myc"
            src.mkdir(parents=True)
            (src / "case.json").write_text('{"id":"myc","main":"Hello.as","extra_args":[]}')
            (src / "Hello.as").write_text("package {\n  public class Hello {}\n}\n")
            a = mutate.generate_mutants([tmp / "cases"], tmp / "out-a", count=3, seed="s")
            b = mutate.generate_mutants([tmp / "cases"], tmp / "out-b", count=3, seed="s")
            self.assertEqual(a["mutants"], 3)
            self.assertEqual((tmp / "out-a/mutations.tsv").read_text(),
                             (tmp / "out-b/mutations.tsv").read_text())
            for case in (tmp / "out-a/cases").iterdir():
                self.assertTrue((case / "case.json").is_file())

    def test_pairwise_matrix_counts_and_options(self):
        with tempfile.TemporaryDirectory() as d:
            tmp = pathlib.Path(d)
            base = tmp / "base"; base.mkdir()
            (base / "Hello.as").write_text("package {}")
            (base / "case.json").write_text('{"id":"b","main":"Hello.as","extra_args":[]}')
            opts = ["-debug=true", "-debug=false", "-optimize=true", "-optimize=false"]
            res = matrix.generate_matrix(base, tmp / "matrix", opts)
            self.assertEqual(res["options"], 4)
            self.assertEqual(res["candidates"], 4 + 6)
            first = sorted((tmp / "matrix/cases").iterdir())[0]
            meta = json.loads((first / "case.json").read_text())
            self.assertEqual(len(meta["extra_args"]), 1)
            self.assertIn("pairwise", meta["note"])


class InventoryTest(unittest.TestCase):
    def test_config_var_extraction_from_synthetic_tree(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            p = root / "apache-flex-sdk-4.16.1-src/modules/compiler/src/java/flex2/compiler/common/X.java"
            p.parent.mkdir(parents=True)
            p.write_text("class X { void cfgSourcePath(String v) {} void cfgKeepAs3Metadata(String v) {} }")
            self.assertEqual(inventory.config_vars(root),
                             {"source-path", "keep-as3-metadata"})


if __name__ == "__main__":
    unittest.main()
