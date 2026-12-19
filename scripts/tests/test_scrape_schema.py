#!/usr/bin/env python3
"""Tests for tools/scrape_schema.py (FLEX-309).

Run with: python3 -m unittest discover -s scripts/tests -v
"""

import importlib.util
import pathlib
import tempfile
import unittest

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
_spec = importlib.util.spec_from_file_location(
    "scrape_schema", REPO_ROOT / "tools" / "scrape_schema.py"
)
scrape_schema = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(scrape_schema)

FIXTURE = """\
package flex2.tools;

public class CommandLineConfiguration
{
    public void cfgAlpha(ConfigurationValue cv, boolean b)
    {
    }

    public static ConfigurationInfo getAlphaInfo()
    {
        return new ConfigurationInfo();
    }

    /*
    public void cfgBeta(ConfigurationValue cv, String s)
    {
    }

    public static ConfigurationInfo getBetaInfo()
    {
        return new ConfigurationInfo(1, "directory");
    }
    */

    // public void cfgGamma(ConfigurationValue cv, String s) {}

    public void cfgDelta(ConfigurationValue cv, String[] paths)
    {
    }

    public static ConfigurationInfo getDeltaInfo()
    {
        return new ConfigurationInfo(-1, "path-element")
        {
            public boolean allowMultiple()
            {
                return true;
            }
        };
    }
}
"""


def write_fixture(root):
    java_root = pathlib.Path(root) / "flex2" / "tools"
    java_root.mkdir(parents=True)
    (java_root / "CommandLineConfiguration.java").write_text(FIXTURE)
    return pathlib.Path(root)


class CollectEntriesTest(unittest.TestCase):
    def test_commented_setters_are_not_live(self):
        with tempfile.TemporaryDirectory() as tmp:
            entries, _children = scrape_schema.collect_entries(write_fixture(tmp))
        self.assertIn("alpha", entries)
        self.assertEqual(entries["alpha"][0], 1)
        self.assertEqual(entries["alpha"][2], ["Bool"])
        # Block-commented and line-commented setters are not
        # registered (Java reflection semantics, FLEX-309 audit).
        self.assertNotIn("beta", entries)
        self.assertNotIn("gamma", entries)
        self.assertIn("delta", entries)
        self.assertEqual(entries["delta"][0], -1)
        self.assertEqual(entries["delta"][1], ["path-element"])


class ExceptionsTest(unittest.TestCase):
    def test_merge_reinserts_baseline_exception(self):
        live = {"alpha": (1, ["Bool"], ["Bool"], "// x:1")}
        exceptions = {
            "beta": (1, ["directory"], ["Str"], "// x:9", "commented out in Java"),
        }
        merged = scrape_schema.merge_exceptions(live, exceptions)
        self.assertEqual(merged["beta"], (1, ["directory"], ["Str"], "// x:9"))

    def test_merge_rejects_now_live_exception(self):
        live = {"alpha": (1, ["Bool"], ["Bool"], "// x:1")}
        exceptions = {"alpha": (1, ["Bool"], ["Bool"], "// x:1", "stale")}
        with self.assertRaises(scrape_schema.ScrapeError):
            scrape_schema.merge_exceptions(live, exceptions)

    def test_discrepancy_report_retains_manifest_entries(self):
        live = {"alpha": (1, ["Bool"], ["Bool"], "// x:1")}
        checked = {
            "alpha": (1, ("Bool",), ("Bool",), "// x:1"),
            "beta": (1, ("directory",), ("Str",), "// x:9"),
        }
        exceptions = {"beta": (1, ["directory"], ["Str"], "// x:9", "reason")}
        problems, retained = scrape_schema.discrepancy_report(live, checked, exceptions)
        self.assertEqual(problems, [])
        self.assertEqual(retained, ["beta"])

    def test_discrepancy_report_flags_unlisted_and_tampered(self):
        live = {"alpha": (1, ["Bool"], ["Bool"], "// x:1")}
        checked = {
            "alpha": (2, ("Bool",), ("Bool",), "// x:1"),
            "gamma": (1, ("Str",), ("Str",), "// x:3"),
        }
        problems, retained = scrape_schema.discrepancy_report(live, checked, {})
        self.assertEqual(retained, [])
        self.assertTrue(any("differs" in p for p in problems), problems)
        self.assertTrue(any("gamma" in p for p in problems), problems)


class ArgNameOverrideTest(unittest.TestCase):
    def test_runtime_shared_library_path_shape(self):
        body = """public String getArgName(int argnum)
        {
            String argName = null;
            if (argnum == 0)
            {
                argName = "path-element";
            }
            else
            {
                argnum = (argnum + 1) % 2;
                if (argnum == 0)
                {
                    argName = "rsl-url";
                }
                else
                {
                    argName = "policy-file-url";
                }
            }
            return argName;
        }"""
        names = scrape_schema.eval_argname_override(body)
        self.assertEqual(names[:3], ["path-element", "rsl-url", "policy-file-url"])
        self.assertEqual(len(names), 11)


if __name__ == "__main__":
    unittest.main()
