import flex2.compiler.common.CompilerConfiguration;
import flex2.compiler.common.Configuration;
import flex2.compiler.mxml.lang.StandardDefs;
import flex2.compiler.mxml.reflect.Event;
import flex2.compiler.mxml.reflect.Type;
import flex2.compiler.mxml.rep.DocumentInfo;
import flex2.compiler.mxml.rep.EventHandler;
import flex2.compiler.mxml.rep.Model;
import flex2.compiler.mxml.rep.MxmlDocument;
import flex2.compiler.mxml.rep.XMLList;
import flex2.compiler.mxml.rep.decl.InitializedPropertyDeclaration;
import macromedia.asc.parser.IdentifierNode;
import macromedia.asc.parser.NodeFactory;

public class CompresRepProbe {

    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    static DocumentInfo info(StandardDefs defs) {
        DocumentInfo info = new DocumentInfo("Compres.mxml", defs);
        info.setClassName("Compres");
        return info;
    }
    static flex2.compiler.mxml.reflect.Type type() {
        return (flex2.compiler.mxml.reflect.Type) java.lang.reflect.Proxy.newProxyInstance(
            flex2.compiler.mxml.reflect.Type.class.getClassLoader(),
            new Class<?>[]{flex2.compiler.mxml.reflect.Type.class},
            (p, m, a) -> {
                switch (m.getName()) {
                    case "getName": return "mx.core.UIComponent";
                    case "toString": return "mx.core.UIComponent";
                    case "hashCode": return 1;
                    case "equals": return p == a[0];
                    case "getTypeTable": return TT;
                    default: return null;
                }
            });
    }
    static flex2.compiler.mxml.reflect.TypeTable TT;
    static flex2.compiler.mxml.reflect.TypeTable tt() throws Exception {
        if (TT == null) {
            TT = new flex2.compiler.mxml.reflect.TypeTable(
                new flex2.compiler.SymbolTable(new Configuration()),
                new flex2.compiler.util.NameMappings(),
                StandardDefs.getStandardDefs("4.0"), null);
            java.lang.reflect.Field f = flex2.compiler.mxml.reflect.TypeTable.class.getDeclaredField("objectType");
            f.setAccessible(true);
            f.set(TT, type());
        }
        return TT;
    }
    static final Event EVENT = new Event() {
        public String getName() { return "click"; }
        public String getTypeName() { return "flash.events.MouseEvent"; }
        public Type getType() { return null; }
        public String getDeprecatedMessage() { return null; }
        public String getDeprecatedReplacement() { return null; }
        public String getDeprecatedSince() { return null; }
        public void setStateName(String name) { }
        public String getStateName() { return null; }
        public boolean isStateSpecific() { return false; }
    };
    public static void main(String[] args) throws Exception {
        StandardDefs defs = StandardDefs.getStandardDefs("4.0");
        flex2.compiler.Source source = new flex2.compiler.Source(
            new flex2.compiler.io.LocalFile(new java.io.File("Compres.mxml")),
            "", "Compres", null, false, true);
        flex2.compiler.CompilationUnit unit = source.newCompilationUnit(null,
            new flex2.compiler.CompilerContext());
        unit.setStandardDefs(defs);
        flex2.compiler.mxml.reflect.TypeTable tt = tt();
        MxmlDocument doc = new MxmlDocument(unit, tt,
            info(defs),
            new CompilerConfiguration(new Configuration()));
        call("event-chain", () -> {
            Model parent = new Model(doc, type(), 0);
            parent.setId("outer", false);
            Model child = new Model(doc, type(), parent, 0);
            child.setParentIndex(1);
            EventHandler h = new EventHandler(child, EVENT, "handler()");
            System.out.println("fn=" + h.getDocumentFunctionName());
        });
        call("xmllist-bindings", () -> {
            XMLList x = new XMLList(doc, type(), null, 0);
            x.setHasBindings(true);
            System.out.println("bindings=" + x.hasBindings());
        });
        call("init-prop-decl", () -> {
            Model model = new Model(doc, type(), 0);
            model.setId("prop", false);
            InitializedPropertyDeclaration d = new InitializedPropertyDeclaration(model, true, 0);
            System.out.println("assign=" + d.getAssignExpr("this"));
            System.out.println("expr=" + d.generateAssignExpr(new NodeFactory(null),
                new java.util.HashSet<String>(), false, null, new IdentifierNode("x", 0)));
        });
    }
}
