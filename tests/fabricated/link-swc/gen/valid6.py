"""Round-6 valid link-swc builders (compat, components, services, metadata)."""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import valid as V
import valid3 as V3

BUILDERS: dict[str, object] = {}


def reg(name):
    def deco(fn):
        BUILDERS[name] = fn
        return fn
    return deco


SUB_APP_AS = """package {
  import spark.components.Application;
  public class SubApp extends Application {
    public function SubApp() { super(); }
  }
}
"""

SVC_XML = """<services-config>
  <services>
    <service id="remoting-service"
             class="flex.messaging.services.RemotingService"
             messageTypes="flex.messaging.messages.RemotingMessage">
      <destination id="d">
        <channels><channel ref="my-amf"/></channels>
      </destination>
    </service>
  </services>
  <channels>
    <channel-definition id="my-amf" class="mx.messaging.channels.AMFChannel">
      <endpoint url="http://localhost:8080/messagebroker/amf"
                class="flex.messaging.endpoints.AMFEndpoint"/>
    </channel-definition>
  </channels>
</services-config>
"""


@reg("mx-compiled-component")
def b_mx_compiled_component(rng):
    return ({"App.mxml": V3.app_mxml(rng),
             "src/SubApp.as": SUB_APP_AS},
            "App.mxml", ["-compiler.source-path+=src",
             "-includes=SubApp"], "mxmlc", {})


@reg("mx-compat30")
def b_mx_compat30(rng):
    return ({"App.mxml": V3.app_mxml(rng)}, "App.mxml",
            ["-compiler.mxml.compatibility-version=3.0.0"], "mxmlc", {})


@reg("mx-compat30-dep")
def b_mx_compat30_dep(rng):
    return ({"App.mxml": V3.app_mxml(rng), "libs/libHiMin.swc": "SWC:libHiMin"},
            "App.mxml",
            ["-compiler.mxml.compatibility-version=3.0.0",
             "-compiler.library-path+=libs/libHiMin.swc",
             "-includes=com.acme.Foo"],
            "mxmlc", {})


@reg("mx-theme-css")
def b_mx_theme_css(rng):
    return ({"App.mxml": V3.app_mxml(rng)}, "App.mxml",
            ["-compiler.theme+=<FLEX>/frameworks/themes/Spark/spark.css"],
            "mxmlc", {})


@reg("mx-services")
def b_mx_services(rng):
    return ({"App.mxml": V3.app_mxml(rng), "svc.xml": SVC_XML},
            "App.mxml", ["-compiler.services+=svc.xml"], "mxmlc", {})


@reg("mx-keepmeta")
def b_mx_keepmeta(rng):
    return ({"App.mxml": V3.app_mxml(rng)}, "App.mxml",
            ["-compiler.keep-as3-metadata+=Bindable",
             "-compiler.keep-as3-metadata+=RemoteClass"], "mxmlc", {})


@reg("c-himinver")
def b_c_himinver(rng):
    v = rng.randrange(100)
    return ({"com/acme/Foo.as": "LIBSRC:libA/com/acme/Foo.as"},
            "", ["-source-path=.", "-include-classes=com.acme.Foo",
                 "-compiler.minimum-supported-version=4.0.0",
                 f"-output=out{v}.swc"], "compc", {"out": f"out{v}.swc"})
