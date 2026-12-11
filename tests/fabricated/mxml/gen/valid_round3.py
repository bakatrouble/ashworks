#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Valid fabricated-mxml cases, part 3: container roots, external XML (v34-v35)."""
from __future__ import annotations

import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from mxml_common import FX, MX_MXNS, S, app  # noqa: E402


def build_valid_c(rng: random.Random) -> list:
    """Return (case-id, files, extra_args) triples. rng is kept for determinism."""
    _ = rng
    cases: list = []

    # v34: mx:Panel root (Container root -> descriptor-declaration path).
    cases.append((
        "v34-panel-root",
        {"Main.mxml": (
            '<?xml version="1.0" encoding="utf-8"?>\n'
            f"<mx:Panel xmlns:fx='{FX}' xmlns:mx='{MX_MXNS}' title='p'>\n"
            "    <mx:Button id='b1' label='x'/>\n"
            "    <mx:Label id='lab' text='hi'/>\n"
            "</mx:Panel>\n"
        )},
        [],
    ))
    # v35: mx:Module root (non-Application root kind).
    cases.append((
        "v35-module-root",
        {"Main.mxml": (
            '<?xml version="1.0" encoding="utf-8"?>\n'
            f"<mx:Module xmlns:fx='{FX}' xmlns:mx='{MX_MXNS}'>\n"
            "    <mx:Button id='b1' label='in module'/>\n"
            "</mx:Module>\n"
        )},
        [],
    ))
    # v36: same as v01 but with -keep (generated-actionscript keep paths).
    cases.append((
        "v36-keep-generated",
        {"Main.mxml": (
            '<?xml version="1.0" encoding="utf-8"?>\n'
            f"<s:Application xmlns:fx='{FX}' xmlns:s='{S}' xmlns:mx='{MX_MXNS}'>\n"
            "    <s:Button id='b1' label='kept'/>\n"
            "</s:Application>\n"
        )},
        ["-keep"],
    ))
    # v37: binding to a non-bindable var with binding warnings on.
    cases.append((
        "v37-binding-warnings",
        {"Main.mxml": (
            '<?xml version="1.0" encoding="utf-8"?>\n'
            f"<s:Application xmlns:fx='{FX}' xmlns:s='{S}' xmlns:mx='{MX_MXNS}'>\n"
            "    <fx:Script><![CDATA[\n"
            "                public var plain:String = 'x';\n"
            "            ]]></fx:Script>\n"
            "    <s:Button id='b1' label='{plain}'/>\n"
            "</s:Application>\n"
        )},
        ["-show-binding-warnings=true"],
    ))
    # v38: two-way binding as child-element text.
    cases.append((
        "v38-twoway-child",
        {"Main.mxml": app(
            "    <fx:Script><![CDATA[\n"
            "                [Bindable] public var g:String = 'x';\n"
            "            ]]></fx:Script>\n"
            "    <s:TextInput id='ti'><s:text>@{g}</s:text></s:TextInput>\n"
        )},
        [],
    ))
    return cases
