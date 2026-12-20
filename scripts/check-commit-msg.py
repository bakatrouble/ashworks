#!/usr/bin/env python3
"""commit-msg hook: enforce the one-line Conventional Commit format.

Usage: check-commit-msg.py <commit-message-file>

Rules (see the "Commit messages" section of the contributor notes):
- exactly one line (a trailing newline and git comment lines are ignored),
- `type(scope): subject` with a required scope,
- type in feat|fix|refactor|perf|docs|test|build|ci|chore|style,
- at most 100 characters in total, no trailing period,
- none of the process words, task ids, model names, local paths or
  sample-corpus names that must not appear in history.
"""
import re
import sys

TYPES = "feat|fix|refactor|perf|docs|test|build|ci|chore|style"
FORMAT = re.compile(rf"^({TYPES})\([a-z0-9][a-z0-9._/-]*\): \S.*$")
MAX_LEN = 100
FORBIDDEN = re.compile(
    r"FLEX-?\d|\bslice[ -]?\d|\blane\b|\bgate\b|\bcensus\b"
    r"|\b(ember|hy4|haiku|luna|terra)\b|claude|opus|sonnet|\bgpt\b|openai|anthropic"
    r"|/home/|~/|\bsdt\b|sdtl2|flashpoint|co-authored-by|htpc|komodo",
    re.IGNORECASE,
)


def problems(message: str) -> list[str]:
    lines = [ln for ln in message.splitlines() if not ln.startswith("#")]
    while lines and not lines[-1].strip():
        lines.pop()
    if len(lines) != 1:
        return [f"message must be exactly one line (found {len(lines)})"]
    subject = lines[0]
    found = []
    if not FORMAT.match(subject):
        found.append(
            "expected `type(scope): subject` with type in "
            f"{TYPES.replace('|', ', ')} and a required scope"
        )
    if len(subject) > MAX_LEN:
        found.append(f"subject is {len(subject)} characters (max {MAX_LEN})")
    if subject.endswith("."):
        found.append("subject must not end with a period")
    hit = FORBIDDEN.search(subject)
    if hit:
        found.append(f"forbidden text in subject: {hit.group(0)!r}")
    return found


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    with open(sys.argv[1], encoding="utf-8") as handle:
        found = problems(handle.read())
    for item in found:
        print(f"commit-msg: {item}", file=sys.stderr)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
