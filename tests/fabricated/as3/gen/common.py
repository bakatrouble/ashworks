"""Shared helpers for deterministic AS3 case generation (stdlib only)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import hashlib
import random as _random

SEED = 20261211


def rng_for(*parts: str) -> _random.Random:
    key = "|".join([str(SEED), *parts])
    digest = hashlib.sha256(key.encode()).digest()
    return _random.Random(int.from_bytes(digest[:8], "big"))


def main_class_name(case_id: str) -> str:
    base = "".join(ch for ch in case_id if ch.isalnum() or ch == "_")
    if not base or base[0].isdigit():
        base = "C" + base
    return base[0].upper() + base[1:]


def package_wrap(class_name: str, body: str, extra_packages: str = "") -> str:
    return (
        "package {\n"
        "import flash.display.Sprite;\n"
        f"public class {class_name} extends Sprite {{\n"
        "public function " + class_name + "() {\n"
        + body
        + "\n}\n}\n}\n" + extra_packages
    )


def full_file(case_id: str, body: str, extra: str = "") -> str:
    return package_wrap(main_class_name(case_id), body, extra)


def pick(rng: _random.Random, items: list[str]) -> str:
    return items[rng.randrange(len(items))]


_counters: dict[str, int] = {}


def cycle(key: str, n: int) -> int:
    """Deterministic round-robin 0..n-1 across calls (call order is fixed)."""
    i = _counters.get(key, 0)
    _counters[key] = i + 1
    return i % n
