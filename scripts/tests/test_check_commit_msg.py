import importlib.util
import pathlib
import unittest

spec = importlib.util.spec_from_file_location(
    "check_commit_msg",
    pathlib.Path(__file__).resolve().parent.parent / "check-commit-msg.py",
)
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)


class CommitMessageTests(unittest.TestCase):
    def ok(self, text):
        self.assertEqual(mod.problems(text), [], text)

    def bad(self, text):
        self.assertTrue(mod.problems(text), text)

    def test_accepts_conventional(self):
        self.ok("feat(ffdec-ir): add direct-IR print family\n")
        self.ok("chore(merge): master\n")
        self.ok("fix(flex-mxml): reject explicit State in v4\n# comment\n")

    def test_rejects_format(self):
        self.bad("add direct-IR print family\n")
        self.bad("feat: missing scope\n")
        self.bad("wip(ffdec-ir): unknown type\n")
        self.bad("feat(ffdec-ir): trailing period.\n")

    def test_rejects_multiline_and_length(self):
        self.bad("feat(a): one\n\nbody\n")
        self.bad("feat(a): " + "x" * 100 + "\n")

    def test_rejects_forbidden_words(self):
        self.bad("feat(abc): FLEX-12 port thing\n")
        self.bad("fix(abc): run in /home/user/x\n")
        self.bad("docs(workspace): update claude notes\n")
        self.bad("test(ffdec-lib): add SDT sample test\n")


if __name__ == "__main__":
    unittest.main()
