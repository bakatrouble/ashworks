#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Valid fabricated-mxml cases, part 1: roots, states, bindings, primitives (v01-v13)."""
from __future__ import annotations

import random
from pathlib import Path  # noqa: F401

import sys
sys.path.insert(0, str(Path(__file__).parent))
from mxml_common import FX, S, MX2006, MX_MXNS, app, script_body, metadata_block


CaseList = list


def build_valid_a(rng: random.Random) -> CaseList:
    """Return (case-id, files, extra_args) triples. rng is kept for determinism."""
    _ = rng
    cases: CaseList = []


    # v01: minimal spark app with Script + event handler + simple binding.
    cases.append((
        "v01-spark-min",
        {"Main.mxml": app(f"    {script_body()}    <s:Button id='b1' label='{{greeting}}' click='onClick(event)'/>\n")},
        [],
    ))
    # v02: minimal mx app with mx components and layout attrs.
    cases.append((
        "v02-mx-min",
        {"Main.mxml": app("    <mx:Button id='b1' label='go' width='120' height='30' x='10' y='10'/>\n"
                          "    <mx:Label id='lab' text='hi' fontSize='14' color='#112233'/>\n", mx=True)},
        [],
    ))
    # v03: Metadata + Style + Declarations blocks together.
    cases.append((
        "v03-meta-style-decl",
        {"Main.mxml": app(
            f"    {metadata_block()}"
            f"    {script_body()}"
            "    <fx:Style>\n                @namespace s 'library://ns.adobe.com/flex/spark';\n"
            "                s|Button { color: #445566; fontSize: 12; }\n            </fx:Style>\n"
            "    <fx:Declarations>\n                <s:ArrayList id='dp' source='{items}'/>\n"
            "                <fx:String id='s1'>plain</fx:String>\n            </fx:Declarations>\n"
            "    <s:Button id='b1' label='x'/>\n"
        )},
        [],
    ))
    # v04: states with SetProperty/SetStyle/AddItems/RemoveChild/Reparent + transitions.
    cases.append((
        "v04-states-full",
        {"Main.mxml": app(
            f"    {script_body()}"
            "    <s:states>\n"
            "                <s:State name='normal'/>\n"
            "                <s:State name='wide' basedOn='normal'/>\n"
            "            </s:states>\n"
            "    <s:transitions>\n"
            "                <s:Transition fromState='normal' toState='wide'>\n"
            "                    <s:Parallel><s:Resize target='{box}' duration='200'/></s:Parallel>\n"
            "                </s:Transition>\n                <s:Transition fromState='*' toState='*' autoReverse='true'>\n"
            "                    <s:Sequence><s:Fade target='{box}' duration='100'/></s:Sequence>\n"
            "                </s:Transition>\n            </s:transitions>\n"
            "    <s:Group id='box'>\n"
            "                <s:Button id='b1' label='one' width.normal='80' width.wide='200' color.wide='#ff0000'/>\n"
            "                <s:Button id='b2' label='two' includeIn='wide' itemDestructionPolicy='never'/>\n"
            "                <s:Label id='lab' text='t' excludeFrom='wide'/>\n"
            "            </s:Group>\n"
        )},
        [],
    ))
    # v05: LEGACY (2006 namespace, version 3) mx states with explicit overrides
    # and transitions: AddChild/RemoveChild/SetProperty/SetEventHandler/SetStyle.
    cases.append((
        "v05-mx-states-overrides",
        {"Main.mxml": (
            '<?xml version="1.0" encoding="utf-8"?>\n'
            f'<mx:Application xmlns:mx="{MX2006}" layout="absolute">\n'
            "    <mx:Script><![CDATA[\n"
            "                import flash.events.Event;\n"
            "                protected function panel_click(e:*):void {}\n"
            "            ]]></mx:Script>\n"
            "    <mx:states>\n"
            "        <mx:State name='loggedOut'/>\n"
            "        <mx:State name='loggedIn' basedOn='loggedOut'>\n"
            "            <mx:AddChild relativeTo='{panel}'><mx:Button id='extra' label='x'/></mx:AddChild>\n"
            "            <mx:SetProperty target='{panel}' name='title' value='hi'/>\n"
            "            <mx:SetStyle target='{panel}' name='backgroundColor' value='#aabbcc'/>\n"
            "            <mx:SetEventHandler target='{panel}' name='click' handler='panel_click(event)'/>\n"
            "            <mx:RemoveChild target='{bye}'/>\n"
            "        </mx:State>\n    </mx:states>\n"
            "    <mx:transitions>\n        <mx:Transition fromState='*' toState='loggedIn'>\n"
            "            <mx:Parallel><mx:WipeDown target='{panel}' duration='150'/></mx:Parallel>\n"
            "        </mx:Transition>\n    </mx:transitions>\n"
            "    <mx:Panel id='panel' title='t'><mx:Button id='bye' label='bye'/></mx:Panel>\n"
            "</mx:Application>\n"
        )},
        [],
    ))
    # v06: two-way binding + function-return + array-element + XML watchers.
    cases.append((
        "v06-bindings-shapes",
        {"Main.mxml": app(
            f"    {script_body()}"
            "    <fx:Declarations>\n"
            "                <fx:XML id='xdoc'><root><a><b>deep</b></a></root></fx:XML>\n"
            "                <fx:XMLList id='xlist'><i>one</i><i>two</i></fx:XMLList>\n"
            "            </fx:Declarations>\n"
            "    <s:TextInput id='ti' text='@{greeting}'/>\n"
            "    <s:Label id='l1' text='{shout()}'/>\n"
            "    <s:Label id='l2' text='{items[0]} {items[count % 3]}'/>\n"
            "    <s:Label id='l3' text='{xdoc.a.b}'/>\n"
            "    <s:Label id='l4' text='{xlist.i[1]}'/>\n"
        )},
        [],
    ))
    # v07: nested/chained bindings and binding on non-visual property.
    cases.append((
        "v07-bindings-nested",
        {"Main.mxml": app(
            f"    {script_body()}"
            "    <s:Group id='g' width='{b1.width + 10}' visible='{count &gt; 1}' "
            "toolTip='{greeting + \"!\"}'>\n"
            "                <s:Button id='b1' label='{greeting}' enabled='{ti.text.length &gt; 0}'/>\n"
            "                <s:TextInput id='ti' text='init'/>\n            </s:Group>\n"
        )},
        [],
    ))
    # v08: fx primitives + Array + Object + Class + Vector.
    cases.append((
        "v08-primitives",
        {"Main.mxml": app(
            "    <fx:Declarations>\n"
            "                <fx:Boolean id='flag'>true</fx:Boolean>\n"
            "                <fx:int id='num'>42</fx:int>\n"
            "                <fx:uint id='unum'>7</fx:uint>\n"
            "                <fx:Number id='fnum'>3.5</fx:Number>\n"
            "                <fx:String id='str'>text</fx:String>\n"
            "                <fx:Class id='cls'>spark.components.Button</fx:Class>\n"
            "                <fx:Array id='arr'><fx:String>a</fx:String><fx:int>1</fx:int></fx:Array>\n"
            "                <fx:Object id='obj'><fx:prop1>va</fx:prop1><fx:prop2>2</fx:prop2></fx:Object>\n"
            "                <fx:Vector type='String' id='vec' fixed='false'>"
            "<fx:String>e1</fx:String><fx:String>e2</fx:String></fx:Vector>\n"
            "                <fx:Vector type='int' id='vec2' fixed='true'>"
            "<fx:int>1</fx:int><fx:int>2</fx:int></fx:Vector>\n"
            "            </fx:Declarations>\n"
            "    <s:Button id='b1' label='{arr[0]}'/>\n"
        )},
        [],
    ))
    # v09: fx:XML with attributes/mixed content/CDATA + XMLList with namespaces.
    cases.append((
        "v09-xml-xmllist",
        {"Main.mxml": app(
            "    <fx:Declarations>\n"
            "                <fx:XML id='cfg' format='xml'><conf mode='fast' count='3'>"
            "<![CDATA[raw <stuff>]]><leaf>tail</leaf></conf></fx:XML>\n"
            "                <fx:XMLList id='rows'><row n='a'/><row n='b'>body</row></fx:XMLList>\n"
            "            </fx:Declarations>\n"
            "    <s:Label id='l1' text='xml content above'/>\n"
        )},
        [],
    ))
    # v10: fx:Model with inline data + source.
    cases.append((
        "v10-model",
        {"Main.mxml": app(
            "    <fx:Declarations>\n"
            "                <fx:Model id='m1'><data><name>bob</name><age>9</age></data></fx:Model>\n"
            "            </fx:Declarations>\n"
            "    <s:Label id='l1' text='{m1.name}'/>\n"
        )},
        [],
    ))
    # v11: RPC tags: HTTPService + WebService + RemoteObject with operations.
    cases.append((
        "v11-rpc",
        {"Main.mxml": app(
            "    <fx:Declarations>\n"
            "                <mx:HTTPService id='hs' url='http://localhost/x' resultFormat='e4x'>\n"
            "                    <mx:request><q>1</q></mx:request>\n                </mx:HTTPService>\n"
            "                <mx:WebService id='ws' wsdl='http://localhost/svc?wsdl'>\n"
            "                    <mx:operation name='getPrice'/>\n                </mx:WebService>\n"
            "                <mx:RemoteObject id='ro' destination='svc'>\n"
            "                    <mx:method name='ping'/>\n                </mx:RemoteObject>\n"
            "            </fx:Declarations>\n"
            "    <s:Button id='b1' label='go' click='hs.send()'/>\n",
            mx=False,
        )},
        [],
    ))
    # v12: Library + Definition + Private tags (Private must be last child).
    cases.append((
        "v12-library-definition",
        {"Main.mxml": app(
            "    <fx:Library>\n"
            "                <fx:Definition name='SharedButton'>\n"
            "                    <s:Button label='from library'/>\n"
            "                </fx:Definition>\n            </fx:Library>\n"
            "    <s:Button id='b1' label='main'/>\n"
            "    <fx:Private><s:Button id='hiddenBtn' label='priv'/></fx:Private>\n"
        )},
        [],
    ))
    # v13: skin with HostComponent metadata, skin parts and skin states.
    skin = (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        f'<s:Skin xmlns:fx="{FX}" xmlns:s="{S}">\n'
        "    <fx:Metadata>[HostComponent('spark.components.Button')]</fx:Metadata>\n"
        "    <s:states><s:State name='up'/><s:State name='over'/>\n"
        "        <s:State name='down'/><s:State name='disabled'/></s:states>\n"
        "    <s:Rect id='background' left='0' right='0' top='0' bottom='0'>\n"
        "        <s:fill><s:SolidColor color.up='0xcccccc' color.over='0xeeeeee'/></s:fill>\n"
        "    </s:Rect>\n"
        "    <s:Label id='labelDisplay' verticalCenter='0' horizontalCenter='0'/>\n"
        "</s:Skin>\n"
    )
    cases.append((
        "v13-skin",
        {"Main.mxml": app("    <s:Button id='b1' label='skinned' skinClass='MySkin'/>\n"),
         "MySkin.mxml": skin},
        [],
    ))
    return cases
