//! Line-structure pins for Halo descriptor rendering
//! (FLEX-74 follow-up 3): descriptor lines feed the shared
//! `Emitter` line counter, so the comma-separator/brace line
//! shapes are load-bearing (debug line maps). These pins lock
//! the exact manual line structure; genco item rendering
//! (inline object/array forms) cannot reproduce it without
//! changing line counts — see docs/workflow/mxml-gencode.md.

use flex_mxml::{GenOptions, generate, parse};

const MX: &str = "xmlns:mx=\"library://ns.adobe.com/flex/mx\"";

fn halo_code() -> String {
    let src = format!(
        "<mx:Application {MX} width=\"100%\"><mx:Button id=\"btn\" label=\"Go\"/></mx:Application>"
    );
    let doc = parse(&src).unwrap_or_else(|e| panic!("parse: {e:?}"));
    generate(&doc, &GenOptions::new("", "HaloLines"))
        .unwrap_or_else(|e| panic!("generate: {e:?}"))
        .code
}

/// The exact Halo descriptor block for a minimal halo document:
/// comma-separator lines, brace lines, and per-entry lines are
/// the Java `DescriptorGenerator` shape the Emitter line
/// counter depends on. Any rendering change here must keep
/// this block line-for-line (see mxml-gencode.md).
#[test]
fn halo_descriptor_block_line_structure_pinned() {
    let code = halo_code();
    let expected = concat!(
        "private var _documentDescriptor_ : mx.core.UIComponentDescriptor = \n",
        "new mx.core.UIComponentDescriptor({\n",
        "  type: mx.core.Application\n",
        "  ,\n",
        "  propertiesFactory: function():Object { return {\n",
        "    width: \"100%\",\n",
        "    childDescriptors: [\n",
        "      new mx.core.UIComponentDescriptor({\n",
        "        type: mx.controls.Button\n",
        "        ,\n",
        "        id: \"btn\"\n",
        "        ,\n",
        "        propertiesFactory: function():Object { return {\n",
        "          label: \"Go\"\n",
        "        }}\n",
        "      })\n",
        "    ]\n",
        "  }}\n",
        "})\n",
    );
    assert!(code.contains(expected), "descriptor block drift:\n{code}");
}
