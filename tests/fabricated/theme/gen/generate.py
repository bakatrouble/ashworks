"""Emit deterministic candidate theme/skin cases to a scratch directory.

All cases are small MXML apps with tiny local stylesheets/skins, using
the same staging as the existing mxml/css-media areas. Candidates that
are known to diverge for reasons outside this slice (theme-validation
warnings from `defaults.css`, missing external stylesheet error shape,
ASC override diagnostics) are intentionally not generated here.
"""
# /// script
# requires-python = ">=3.11
# ///

from __future__ import annotations

import argparse
import json
import pathlib

APP_HEAD = '''<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark" xmlns:mx="library://ns.adobe.com/flex/mx">
'''
APP_TAIL = '</s:Application>\n'

STYLE_APP = APP_HEAD + '''  <fx:Style source="theme.css"/>
  <s:Button id="b" label="Hi"/>
''' + APP_TAIL
BUTTON_APP = APP_HEAD + '  <s:Button id="b" label="Hi"/>\n' + APP_TAIL
MX_APP = APP_HEAD + '  <mx:Button id="b" label="Hi"/>\n' + APP_TAIL
STATES_APP = APP_HEAD + '''  <s:Button id="b" label="Hi"/>
  <s:states>
    <s:State name="normal"/>
    <s:State name="hovered"/>
  </s:states>
''' + APP_TAIL

SKIN = '''package skins {
 import spark.skins.spark.ButtonSkin;
 public class TinySkin extends ButtonSkin {
  public function TinySkin() { super(); }
 }
}
'''
SKIN_STATES = '''package skins {
 import spark.skins.spark.ButtonSkin;
 public class TinySkin extends ButtonSkin {
  public function TinySkin() { super(); }
  override public function set label(value:String):void { super.label = value; }
 }
}
'''

CSS_NS = '@namespace s "library://ns.adobe.com/flex/spark";\n'
CSS_MXNS = '@namespace mx "library://ns.adobe.com/flex/mx";\n'


def emit(out_dir: pathlib.Path) -> list[dict]:
    cands: list[dict] = []

    def add(cid, files, main="Main.mxml", argv=()):
        d = out_dir / cid
        d.mkdir(parents=True, exist_ok=True)
        for rel, val in files.items():
            p = d / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(val if isinstance(val, bytes) else val.encode())
        cands.append({"id": cid, "main": main, "argv": list(argv)})

    # External stylesheet via <fx:Style source> — StyleNode +
    # CssCompiler.parse1 + theme-sheet harvest paths.
    styles = {
        "basic": CSS_NS + "s|Button { color: #ff0000; }\n",
        "two-rules": CSS_NS + "s|Button { color: #ff0000; }\ns|Label { fontSize: 14; }\n",
        "mxns": CSS_NS + CSS_MXNS + "mx|Button { color: #00ff00; }\n",
        "descendant": CSS_NS + "s|Application s|Button { color: blue; }\n",
        "pseudo": CSS_NS + "s|Button:hover { color: blue; }\n",
        "class-sel": CSS_NS + ".btn { color: #ff0000; }\n",
        "global": "global { color: #ff0000; }\n",
        "media": CSS_NS + "@media screen { s|Button { color: red; } }\n",
        "import": CSS_NS + '@import "extra.css";\ns|Button { color: red; }\n',
        "comment": "# comment\n" + CSS_NS + "s|Button { color: red; }\n",
        "empty": "",
        "charset": '@charset "UTF-8";\n' + CSS_NS + "s|Button { color: red; }\n",
        "advanced": CSS_NS + "s|Button#b { color: red; }\n",
        "propertyname": CSS_NS + "s|Button { color: ClassReference(\"mx.controls.Button\"); }\n",
    }
    for name, css in styles.items():
        files = {"Main.mxml": STYLE_APP, "theme.css": css}
        if name == "import":
            files["extra.css"] = CSS_NS + "s|Label { color: green; }\n"
        add(f"theme-v-style-{name}-00", files)

    # Spark built-in theme sheet via -theme (already matching).
    flex = str(pathlib.Path.home() / "Applications" / "apache-flex-sdk-4.16.1-bin")
    spark = f"{flex}/frameworks/themes/Spark/spark.css"
    halo = f"{flex}/frameworks/themes/Halo/halo.swc"
    for name, app in (("spark", BUTTON_APP), ("mx", MX_APP), ("states", STATES_APP)):
        add(f"theme-v-builtin-{name}-00", {"Main.mxml": app}, argv=[f"-theme={spark}"])
    add("theme-v-halo-00", {"Main.mxml": MX_APP}, argv=[f"-theme={halo}"])

    # skinClass resolution and skin codegen.
    skins = {
        "tiny": SKIN,
        "states": SKIN_STATES,
        "duplicate": SKIN.replace("public function TinySkin() { super(); }", ""),
    }
    for name, skin in skins.items():
        files = {
            "Main.mxml": BUTTON_APP.replace(
                '<s:Button id="b" label="Hi"/>',
                '<s:Button id="b" label="Hi" skinClass="skins.TinySkin"/>',
            ),
            "skins/TinySkin.as": skin,
        }
        add(f"theme-v-skin-{name}-00", files)

    # State-specific style attributes (states/SetStyleOverride).
    state_cases = {
        "color": '<s:Button id="b" label="Hi" color.hovered="#ff0000"/>',
        "skin": '<s:Button id="b" label="Hi" skinClass.hovered="skins.TinySkin"/>',
        "alph": '<s:Button id="b" label="Hi" alpha.hovered="0.5"/>',
        "two": '<s:Button id="b" label="Hi" color.hovered="#ff0000" alpha.normal="1"/>',
    }
    for name, tag in state_cases.items():
        files = {
            "Main.mxml": STATES_APP.replace('<s:Button id="b" label="Hi"/>', tag),
            "skins/TinySkin.as": SKIN,
        }
        add(f"theme-v-state-{name}-00", files)

    # Inline <fx:Style> combined with a skin (styles + skin codegen).
    inline = APP_HEAD + '''  <fx:Style>
    @namespace s "library://ns.adobe.com/flex/spark";
    s|Button { color: #0000ff; }
  </fx:Style>
  <s:Button id="b" label="Hi" skinClass="skins.TinySkin"/>
''' + APP_TAIL
    add("theme-v-inline-skin-00", {"Main.mxml": inline, "skins/TinySkin.as": SKIN})

    # Round 2: state-specific style/styleName variants and mx skins
    # (StatesModel / ComponentBuilder / TypeTable.StyleHelper paths).
    state2 = {
        "label": '<s:Button id="b" label="Hi" label.hovered="Bye"/>',
        "width": '<s:Button id="b" label="Hi" width.hovered="100"/>',
        "visible": '<s:Button id="b" label="Hi" visible.hovered="false"/>',
        "stylename": '<s:Button id="b" label="Hi" styleName.hovered="other"/>',
        "normal": '<s:Button id="b" label="Hi" color.normal="#ff0000"/>',
        "threestates": '<s:Button id="b" label="Hi" color.hovered="#ff0000" color.down="#00ff00" alpha.normal="0.5"/>',
        "mxstyle": '<mx:Button id="b" label="Hi" color.hovered="#ff0000"/>',
        "mxskin": '<mx:Button id="b" label="Hi" styleName="mySkin"/>',
        "groupstyle": '<s:Group id="g" width.hovered="100"><s:Button id="b" label="Hi"/></s:Group>',
    }
    for name, tag in state2.items():
        app = STATES_APP.replace('<s:Button id="b" label="Hi"/>', tag)
        add(f"theme-v-state2-{name}-00", {"Main.mxml": app, "skins/TinySkin.as": SKIN})

    # Skin variants: mx ProgrammaticSkin and a skin with [Style] metadata.
    mx_skin = '''package skins {
 import mx.skins.ProgrammaticSkin;
 public class MxSkin extends ProgrammaticSkin {
  public function MxSkin() { super(); }
 }
}
'''
    style_skin = '''package skins {
 import spark.skins.spark.ButtonSkin;
 [Style(name="accentColor", type="uint", format="Color")]
 public class StyledSkin extends ButtonSkin {
  public function StyledSkin() { super(); }
 }
}
'''
    for name, skin, tag in (
        ("mx", mx_skin, '<mx:Button id="b" label="Hi" styleName="mySkin"/>'),
        ("styled", style_skin, '<s:Button id="b" label="Hi" skinClass="skins.StyledSkin"/>'),
    ):
        files = {
            "Main.mxml": BUTTON_APP.replace('<s:Button id="b" label="Hi"/>', tag),
            "skins/TinySkin.as": skin,
        }
        add(f"theme-v-skin2-{name}-00", files)

    # Built-in theme with stateful/mx apps (theme harvest + skin codegen).
    flex = str(pathlib.Path.home() / "Applications" / "apache-flex-sdk-4.16.1-bin")
    spark = f"{flex}/frameworks/themes/Spark/spark.css"
    halo = f"{flex}/frameworks/themes/Halo/halo.swc"
    for name, app, theme in (
        ("spark-state", STATES_APP, spark),
        ("halo-spark", BUTTON_APP, halo),
        ("spark-mx", MX_APP, spark),
    ):
        add(f"theme-v-theme2-{name}-00", {"Main.mxml": app}, argv=[f"-theme={theme}"])

    (out_dir / "manifest.json").write_text(json.dumps(cands, indent=1) + "\n")
    print(f"emitted {len(cands)} candidates to {out_dir}")
    return cands


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    emit(pathlib.Path(ap.parse_args().out))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
