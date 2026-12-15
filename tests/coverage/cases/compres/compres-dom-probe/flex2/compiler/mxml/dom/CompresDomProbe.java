package flex2.compiler.mxml.dom;

import flex2.compiler.mxml.Token;
import java.io.StringWriter;

public class CompresDomProbe {

    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    public static void main(String[] args) {
        call("cdata-start", () -> {
            CDATANode n = new CDATANode();
            n.image = "hello world";
            n.inCDATA = true;
            StringWriter w = new StringWriter();
            n.toStartElement(w);
            n.toEndElement(w);
            System.out.println("cdata xml=" + w.toString() + " str=" + n.toString());
            n.inCDATA = false;
            n.image = "  ";
            StringWriter w2 = new StringWriter();
            n.toStartElement(w2);
            System.out.println("plain=" + w2.toString() + " ws=" + n.isWhitespace());
            n.image = "0123456789012345";
            System.out.println("long=" + n.toString());
        });
        call("scriptnode", () -> {
            ScriptNode s = new ScriptNode("", "", 0);
            CDATANode c = new CDATANode();
            c.image = "var x:int = 1;";
            s.setSourceFile(c);
            System.out.println("text=" + s.getText() + " count=" + s.getChildCount()
                + " children=" + s.getChildren().size() + " at0=" + s.getChildAt(0));
        });
        call("xmlnode", () -> {
            XMLNode x = new XMLNode("", "", 0);
            Node[] kids = { new CDATANode(), new ScriptNode("", "", 0) };
            x.setSourceFile(kids);
            System.out.println("count=" + x.getChildCount() + " children=" + x.getChildren().size()
                + " at0=" + x.getChildAt(0));
        });
        call("primitivenode", () -> {
            PrimitiveNode p = new NumberNode("", "", 0);
            CDATANode c = new CDATANode();
            c.image = "42";
            p.setSourceFile(c);
            System.out.println("count=" + p.getChildCount() + " children=" + p.getChildren().size()
                + " at0=" + p.getChildAt(0));
        });
        call("mxml-token", () -> {
            Token t = new Token(1, "image");
            System.out.println("value=" + t.getValue() + " str=" + t.toString());
            Token t2 = new Token(2);
            System.out.println("value2=" + t2.getValue() + " str2=" + t2.toString());
        });
    }
}
