#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Valid fabricated-mxml cases, part 2: skins, renderers, attrs, RPC, misc (v14-v27)."""
from __future__ import annotations

import random

import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from mxml_common import FX, S, MX_MXNS, app, script_body


def build_valid_b(rng: random.Random) -> list:
    """Return (case-id, files, extra_args) triples. rng is kept for determinism."""
    _ = rng
    cases: list = []

    # v14: itemRenderers: inline fx:Component + ClassReference outer-doc class.
    cases.append((
        "v14-itemrenderers",
        {"Main.mxml": app(
            f"    {script_body()}"
            "    <s:List id='list1' dataProvider='{items}'>\n"
            "                <s:itemRenderer>\n                    <fx:Component>\n"
            "                        <s:ItemRenderer><s:Label text='{data}'/></s:ItemRenderer>\n"
            "                    </fx:Component>\n                </s:itemRenderer>\n"
            "            </s:List>\n"
            "    <mx:List id='list2' dataProvider='{items}' itemRenderer='MyRenderer'/>\n",
        ),
         "MyRenderer.mxml": (
             '<?xml version="1.0" encoding="utf-8"?>\n'
             f'<mx:Label xmlns:mx="{MX_MXNS}" xmlns:fx="{FX}" text="{{data}}"/>\n'
         )},
        [],
    ))
    # v15: attribute types: Boolean/Number/Array (comma + brackets)/Object/Class/Function/Embed/ClassReference.
    png = None  # written by emit_assets below; placeholder replaced in main()
    cases.append((
        "v15-attr-types",
        {"Main.mxml": app(
            "    <fx:Script><![CDATA[\n"
            "                public function fmt(o:Object):String { return String(o); }\n"
            "                public var klass:Class = spark.components.Button;\n"
            "            ]]></fx:Script>\n"
            "    <s:Button id='b1' label='t' visible='true' enabled='false' alpha='0.5' rotation='15'\n"
            "        width='100' height='22' x='5' y='5'/>\n"
            "    <mx:Label id='lab' text='hi' fontFamily='Arial' fontSize='12' fontWeight='bold'/>\n"
            "    <s:BitmapImage id='img' source=\"@Embed(source='dot.png')\"/>\n"
        )},
        [],
    ))
    # v16: ClassReference (skinClass string) + Function-typed attribute (labelFunction).
    cases.append((
        "v16-class-function-attrs",
        {"Main.mxml": app(
            "    <fx:Script><![CDATA[\n"
            "                [Bindable] public var cols:Array = [{label: 'a'}, {label: 'b'}];\n"
            "                public function fmt(item:Object):String { return String(item.label); }\n"
            "            ]]></fx:Script>\n"
            "    <s:List id='lst' dataProvider='{cols}' labelFunction='fmt'/>\n"
            "    <s:Button id='b1' label='skinned' skinClass='spark.skins.spark.ButtonSkin'/>\n"
        )},
        [],
    ))
    # v17: custom namespace via local "*" with sibling component.
    cases.append((
        "v17-local-ns",
        {"Main.mxml": app("    <s:VGroup xmlns:local='*'>\n"
                          "                <local:Badge id='badge' title='hi'/>\n"
                          "            </s:VGroup>\n"),
         "Badge.mxml": (
             '<?xml version="1.0" encoding="utf-8"?>\n'
             f'<s:Group xmlns:fx="{FX}" xmlns:s="{S}">\n'
             "    <fx:Script><![CDATA[\n"
             "            [Bindable] public var title:String = '';\n"
             "        ]]></fx:Script>\n"
             "    <s:Label text='{title}'/>\n</s:Group>\n"
         )},
        [],
    ))
    # v18: custom namespace via manifest file + -namespace flag.
    cases.append((
        "v18-manifest-ns",
        {"Main.mxml": (
            '<?xml version="1.0" encoding="utf-8"?>\n'
            f'<s:Application xmlns:fx="{FX}" xmlns:s="{S}" xmlns:mx="{MX_MXNS}" '
            "xmlns:comp='http://example.com/comp'>\n"
            "    <comp:Badge id='badge' title='yo'/>\n</s:Application>\n"
        ),
         "Badge.mxml": (
             '<?xml version="1.0" encoding="utf-8"?>\n'
             f'<s:Group xmlns:fx="{FX}" xmlns:s="{S}">\n'
             "    <fx:Script><![CDATA[\n"
             "            [Bindable] public var title:String = '';\n"
             "        ]]></fx:Script>\n"
             "    <s:Label text='{title}'/>\n</s:Group>\n"
         ),
         "manifest.xml": (
             "<?xml version='1.0'?>\n<component-manifest>\n"
             "    <component id='Badge' class='Badge'/>\n</component-manifest>\n"
         )},
        ["-namespace", "http://example.com/comp", "manifest.xml", "--"],
    ))
    # v19: fx:DesignLayer grouping + layered children.
    cases.append((
        "v19-reparent-layer",
        {"Main.mxml": app(
            "    <s:states><s:State name='a'/><s:State name='b' basedOn='a'/></s:states>\n"
            "    <s:Group id='g1'>\n"
            "                <fx:DesignLayer id='layer1'>\n"
            "                    <s:Button id='b1' label='layered'/>\n"
            "                    <fx:DesignLayer id='nested'>\n"
            "                        <s:Label id='lab' text='deep'/>\n"
            "                    </fx:DesignLayer>\n"
            "                </fx:DesignLayer>\n"
            "                <s:Button id='moving' label='m'/>\n"
            "            </s:Group>\n"
            "    <s:Group id='g2' includeIn='b'/>\n"
        )},
        [],
    ))
    # v20: effects as property values + inline effect triggers.
    cases.append((
        "v20-effects",
        {"Main.mxml": app(
            "    <s:Button id='b1' label='fx' showEffect='{myFade}' hideEffect='{myFade}'/>\n"
            "    <fx:Declarations>\n"
            "                <s:Fade id='myFade' duration='250' alphaFrom='0' alphaTo='1'/>\n"
            "                <mx:Glow id='myGlow' color='#ff0000' duration='300'/>\n"
            "            </fx:Declarations>\n"
        )},
        [],
    ))
    # v21: mx containers nesting + constraint attrs + repeater-ish dataProvider binding.
    cases.append((
        "v21-mx-containers",
        {"Main.mxml": app(
            f"    {script_body()}"
            "    <mx:VBox id='vb' width='100%' height='100%' verticalGap='4' paddingLeft='6'>\n"
            "                <mx:HBox id='hb'><mx:Button label='a'/><mx:Spacer width='10'/></mx:HBox>\n"
            "                <mx:Canvas id='cv' width='200' height='100'>\n"
            "                    <mx:Label text='{greeting}' x='5' y='5'/>\n"
            "                </mx:Canvas>\n"
            "                <mx:DataGrid id='dg' dataProvider='{items}' width='200'/>\n"
            "            </mx:VBox>\n",
            mx=True,
        )},
        [],
    ))
    # v22: spark DataGroup + layout + skinClass + skin parts wiring.
    cases.append((
        "v22-datagroup-layout",
        {"Main.mxml": app(
            f"    {script_body()}"
            "    <s:DataGroup id='dg' dataProvider='{items}' clipAndEnableScrolling='true'>\n"
            "                <s:layout><s:VerticalLayout gap='2'/></s:layout>\n"
            "                <s:itemRenderer><fx:Component><s:ItemRenderer>\n"
            "                    <s:Label text='{data}'/>\n"
            "                </s:ItemRenderer></fx:Component></s:itemRenderer>\n"
            "            </s:DataGroup>\n"
        )},
        [],
    ))
    # v23: @Resource directive (string-typed property) with a real bundle.
    cases.append((
        "v23-at-resource",
        {"Main.mxml": app(
            "    <s:Button id='b1' label=\"@Resource(bundle='MyBundle', key='okLabel')\"/>\n"
            "    <s:Label id='l1' text=\"@Resource(bundle='MyBundle', key='hi')\"/>\n"
        ),
         "locale/en_US/MyBundle.properties": "okLabel=Okay\nhi=Hello there\n"},
        ["-locale", "en_US", "-source-path", "locale/en_US", "--"],
    ))
    # v24: @Embed of a PNG + @Embed with mimeType + symbol.
    cases.append((
        "v24-embed",
        {"Main.mxml": (
            '<?xml version="1.0" encoding="utf-8"?>\n'
            f'<s:Application xmlns:fx="{FX}" xmlns:s="{S}" xmlns:mxm="{MX_MXNS}">\n'
            "    <fx:Script><![CDATA[\n"
            "                [Embed(source='dot.png')]\n"
            "                [Bindable] public var dot:Class;\n"
            "            ]]></fx:Script>\n"
            "    <s:BitmapImage id='img' source=\"@Embed(source='dot.png')\"/>\n"
            "    <mxm:Image id='img2' source=\"@Embed(source='dot.png')\" width='4' height='4'/>\n"
            "</s:Application>\n"
        )},
        [],
    ))
    # v25: untyped Array attribute shapes: comma list, bracket list, element tags.
    cases.append((
        "v25-array-attrs",
        {"Main.mxml": app(
            "    <fx:Script><![CDATA[\n"
            "                [Bindable] public var cols:Array = ['x', 'y'];\n"
            "            ]]></fx:Script>\n"
            "    <mx:DataGrid id='dg' dataProvider='{cols}'/>\n"
            "    <s:List id='list1' dataProvider='{cols}'/>\n"
        )},
        [],
    ))
    # v26: fx:Reparent as a UI-component child (destination context) with disjoint states.
    cases.append((
        "v26-array-reparent",
        {"Main.mxml": app(
            "    <s:states><s:State name='a'/><s:State name='b' basedOn='a'/></s:states>\n"
            "    <s:Group id='g1'><s:Button id='moving' label='m' includeIn='a'/></s:Group>\n"
            "    <s:Group id='g2' includeIn='b'><fx:Reparent target='moving' includeIn='b'/></s:Group>\n"
        )},
        [],
    ))
    # v27: fx:Array with mixed entry kinds (primitives + component).
    cases.append((
        "v27-fxarray-mixed",
        {"Main.mxml": app(
            "    <fx:Declarations>\n"
            "                <fx:Array id='mix'>\n"
            "                    <fx:String>plain</fx:String>\n"
            "                    <fx:int>7</fx:int>\n"
            "                    <s:Button label='in array'/>\n"
            "                </fx:Array>\n"
            "            </fx:Declarations>\n"
            "    <s:Button id='b1' label='x'/>\n"
        )},
        [],
    ))
    # v28: fx:Binding declaration tags (one-way + two-way).
    cases.append((
        "v28-fx-binding",
        {"Main.mxml": app(
            f"    {script_body()}"
            "    <fx:Declarations>\n"
            "            </fx:Declarations>\n"
            "    <fx:Binding source='ti.text' destination='lab.text'/>\n"
            "    <fx:Binding source='greeting' destination='lab2.text' twoWay='true'/>\n"
            "    <s:TextInput id='ti' text='hi'/>\n"
            "    <s:Label id='lab' text=''/>\n"
            "    <s:Label id='lab2' text=''/>\n"
        )},
        [],
    ))
    # v29: RPC operations with request/arguments children + result handlers.
    cases.append((
        "v29-rpc-args",
        {"Main.mxml": app(
            "    <fx:Script><![CDATA[\n"
            "                import mx.rpc.events.ResultEvent;\n"
            "                protected function onResult(e:ResultEvent):void {}\n"
            "            ]]></fx:Script>\n"
            "    <fx:Declarations>\n"
            "                <mx:WebService id='ws' wsdl='http://localhost/svc?wsdl' result='onResult(event)'>\n"
            "                    <mx:operation name='getPrice'>\n"
            "                        <mx:request><sym>A</sym><qty>2</qty></mx:request>\n"
            "                    </mx:operation>\n"
            "                </mx:WebService>\n"
            "                <mx:RemoteObject id='ro' destination='svc' result='onResult(event)'>\n"
            "                    <mx:method name='ping'>\n"
            "                        <mx:arguments><x>1</x></mx:arguments>\n"
            "                    </mx:method>\n"
            "                </mx:RemoteObject>\n"
            "            </fx:Declarations>\n"
            "    <s:Button id='b1' label='go' click='ws.getPrice.send()'/>"
            "    <s:Button id='b2' label='go2' click='ro.ping.send()'/>\n"
        )},
        [],
    ))
    # v30: Flex4 state-specific event handler + percent-proxied attrs.
    cases.append((
        "v30-state-event-percent",
        {"Main.mxml": app(
            "    <fx:Script><![CDATA[\n"
            "                protected function go(e:*):void {}\n"
            "            ]]></fx:Script>\n"
            "    <s:states><s:State name='a'/><s:State name='b' basedOn='a'/></s:states>\n"
            "    <s:Button id='b1' label='go' click='go(event)' click.b='go(event)' alpha.a='0.5'/>\n"
            "    <s:Rect id='r1' width='50%' height='50' includeIn='b'/>\n"
        )},
        [],
    ))
    # v31: deprecated component (mx.graphics.Stroke) as a stroke value.
    cases.append((
        "v31-deprecated",
        {"Main.mxml": app(
            "    <s:Rect id='r1' left='0' top='0' width='60' height='30'>\n"
            "                <s:stroke><mx:Stroke color='#112233' weight='2'/></s:stroke>\n"
            "            </s:Rect>\n"
            "    <s:Button id='b1' label='x'/>\n"
        )},
        [],
    ))
    # v32: fx:Function primitive with CDATA body.
    cases.append((
        "v32-function-prim",
        {"Main.mxml": app(
            "    <fx:Declarations>\n"
            "                <fx:Function id='fn'>trace('hi');</fx:Function>\n"
            "            </fx:Declarations>\n"
            "    <s:Button id='b1' label='x'/>\n"
        )},
        [],
    ))
    # v33: fx:Model with external source file.
    cases.append((
        "v33-model-source",
        {"Main.mxml": app(
            "    <fx:Declarations>\n"
            "                <fx:Model id='m1' source='model.xml'/>\n"
            "            </fx:Declarations>\n"
            "    <s:Label id='l1' text='{m1.name}'/>\n"
        ),
         "model.xml": "<data><name>zed</name></data>\n"},
        [],
    ))
    return cases
