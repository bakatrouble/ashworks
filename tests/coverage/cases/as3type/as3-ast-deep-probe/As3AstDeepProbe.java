import flex2.compiler.SymbolTable;
import flex2.compiler.CompilationUnit;
import flex2.compiler.as3.reflect.As3Class;
import flex2.compiler.as3.reflect.NodeMagic;
import flex2.compiler.as3.reflect.TypeTable;
import flex2.compiler.as3.InheritanceEvaluator;
import flex2.compiler.as3.binding.TypeAnalyzer;
import flex2.compiler.as3.managed.ManagedClassInfo;
import flex2.compiler.as3.managed.ManagedSecondPassEvaluator;
import flex2.compiler.common.Configuration;
import macromedia.asc.parser.*;
import macromedia.asc.util.Context;
import macromedia.asc.util.ContextStatics;
import macromedia.asc.util.ObjectList;
import java.util.*;
import java.lang.reflect.*;

/** Direct exercise of the AS3 reflection/evaluation surface on a parsed syntax tree. */
public class As3AstDeepProbe {
    static class DummyBuilder extends macromedia.asc.semantics.Builder {
        public void build(Context c, macromedia.asc.semantics.ObjectValue o) {}
    }
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }
    static Object invoke(Object t, Class<?> k, String n, Class<?>[] ty, Object... a) throws Exception {
        Method m = k.getDeclaredMethod(n, ty); m.setAccessible(true); return m.invoke(t, a);
    }

    static final String SOURCE =
        "package probe {\n" +
        "  [Bindable]\n" +
        "  [HostComponent(\"spark.components.Button\")]\n" +
        "  public class DeepProbe extends flash.display.Sprite implements flash.events.IEventDispatcher {\n" +
        "    public var field:String;\n" +
        "    private var hidden:int;\n" +
        "    public function DeepProbe(a:int, b:String) { hidden = a; }\n" +
        "    public function get prop():int { return hidden; }\n" +
        "    public function set prop(v:int):void { hidden = v; }\n" +
        "    public function method(x:Vector.<String>):void {}\n" +
        "    [Bindable(event=\"change\")]\n" +
        "    public function annotated():String { return field; }\n" +
        "  }\n" +
        "}\n";

    static Set<Node> visited() { return Collections.newSetFromMap(new IdentityHashMap<Node, Boolean>()); }

    static ClassDefinitionNode findClass(Node node, Set<Node> seen) {
        if (node == null || !seen.add(node)) return null;
        if (node instanceof ClassDefinitionNode) return (ClassDefinitionNode) node;
        if (node instanceof StatementListNode) {
            StatementListNode sl = (StatementListNode) node;
            if (sl.items != null) {
                for (int i = 0; i < sl.items.size(); i++) {
                    ClassDefinitionNode c = findClass(sl.items.get(i), seen);
                    if (c != null) return c;
                }
            }
        }
        if (node instanceof PackageDefinitionNode) return findClass(((PackageDefinitionNode) node).statements, seen);
        if (node instanceof ProgramNode) {
            ProgramNode p = (ProgramNode) node;
            if (p.clsdefs != null) {
                for (int i = 0; i < p.clsdefs.size(); i++) {
                    ClassDefinitionNode c = findClass(p.clsdefs.get(i), seen);
                    if (c != null) return c;
                }
            }
            return findClass(p.statements, seen);
        }
        return null;
    }

    static MetaDataNode findMetaData(Node node, Set<Node> seen) {
        if (node == null || !seen.add(node)) return null;
        if (node instanceof MetaDataNode) return (MetaDataNode) node;
        if (node instanceof StatementListNode) {
            StatementListNode sl = (StatementListNode) node;
            if (sl.items != null) {
                for (int i = 0; i < sl.items.size(); i++) {
                    MetaDataNode m = findMetaData(sl.items.get(i), seen);
                    if (m != null) return m;
                }
            }
        }
        if (node instanceof PackageDefinitionNode) return findMetaData(((PackageDefinitionNode) node).statements, seen);
        if (node instanceof ProgramNode) return findMetaData(((ProgramNode) node).statements, seen);
        return null;
    }

    public static void main(String[] args) throws Exception {
        final Context cx = new Context(new ContextStatics());
        final ProgramNode prog = new Parser(cx, new InputBuffer(SOURCE, "DeepProbe.as"), "DeepProbe.as", false).parseProgram();
        final ClassDefinitionNode cls = findClass(prog, visited());
        MetaDataNode tmp = null;
        if (cls != null && cls.metaData != null && cls.metaData.items != null) {
            for (int i = 0; i < cls.metaData.items.size(); i++) {
                if (cls.metaData.items.get(i) instanceof MetaDataNode) {
                    tmp = (MetaDataNode) cls.metaData.items.get(i);
                    break;
                }
            }
        }
        final MetaDataNode meta = tmp;
        MetaDataNode hostTmp = null;
        if (cls != null && cls.metaData != null && cls.metaData.items != null
                && cls.metaData.items.size() > 1
                && cls.metaData.items.get(1) instanceof MetaDataNode) {
            hostTmp = (MetaDataNode) cls.metaData.items.get(1);
        }
        final MetaDataNode hostMeta = hostTmp;
        System.out.println("parsed class=" + (cls == null ? "null" : NodeMagic.getClassName(cls))
                           + " meta=" + (meta == null ? "null" : meta.getId()));

        final flex2.compiler.CompilerContext cc = new flex2.compiler.CompilerContext();
        cc.setAscContext(cx);
        final flex2.compiler.Source source = new flex2.compiler.Source(
                new flex2.compiler.io.LocalFile(new java.io.File("DeepProbe.as")),
                "", "probe.DeepProbe", null, false, true);
        final CompilationUnit unit = source.newCompilationUnit(null, cc);
        unit.setSyntaxTree(prog);
        unit.setStandardDefs(flex2.compiler.mxml.lang.StandardDefs.getStandardDefs("4.0"));
        final SymbolTable st = new SymbolTable(new Configuration());
        final TypeTable tt = new TypeTable(st);
        final TypeAnalyzer ta = new TypeAnalyzer(st);

        call("nodemagic-class", () -> System.out.println("name=" + NodeMagic.getClassName(cls)));
        call("nodemagic-package", () -> System.out.println("pkg=" + NodeMagic.getPackageName(cls)));
        call("nodemagic-varnames", () -> {
            System.out.println("var=" + NodeMagic.getVariableName((VariableDefinitionNode) cls.statements.items.get(0)));
            System.out.println("vtype=" + NodeMagic.getVariableTypeName((VariableDefinitionNode) cls.statements.items.get(0)));
            System.out.println("binding=" + NodeMagic.getVariableBinding((VariableDefinitionNode) cls.statements.items.get(0)));
        });
        call("nodemagic-functions", () -> {
            for (int i = 0; i < cls.statements.items.size(); i++) {
                Node n = cls.statements.items.get(i);
                if (n instanceof FunctionDefinitionNode) {
                    FunctionDefinitionNode f = (FunctionDefinitionNode) n;
                    System.out.println("fn=" + NodeMagic.getFunctionName(f)
                        + " unq=" + NodeMagic.getUnqualifiedFunctionName(f)
                        + " type=" + NodeMagic.getFunctionTypeName(f));
                    System.out.println("fnparams=" + NodeMagic.getFunctionParamCount(f)
                        + " p0=" + (NodeMagic.getFunctionParamCount(f) > 0
                            ? NodeMagic.getFunctionParamTypeName(f, 0) : "-"));
                }
            }
        });
        call("nodemagic-meta", () -> System.out.println("md=" + NodeMagic.getMetaData(cls)));
        call("nodemagic-attrs", () -> System.out.println("attrs=" + NodeMagic.getAttributes(cls)));
        call("nodemagic-getter-setter", () -> {
            for (int i = 0; i < cls.statements.items.size(); i++) {
                Node n = cls.statements.items.get(i);
                if (n instanceof FunctionDefinitionNode) {
                    System.out.println("get=" + NodeMagic.functionIsGetter((FunctionDefinitionNode) n)
                        + " set=" + NodeMagic.functionIsSetter((FunctionDefinitionNode) n));
                }
            }
        });
        call("as3class-cframe", () -> {
            macromedia.asc.semantics.QName qn = new macromedia.asc.semantics.QName(null, "DeepProbe");
            cls.cframe = macromedia.asc.semantics.TypeValue.defineTypeValue(cx, new DummyBuilder(), qn, 0);
            System.out.println("cframe set");
        });
        final As3Class a = new As3Class(cls, tt);
        call("as3class-freeze", () -> a.freeze());
        call("as3class-name", () -> System.out.println("name=" + a.getName() + " super=" + a.getSuperTypeName()
                + " ifaces=" + Arrays.toString(a.getInterfaceNames())));
        call("as3class-meta", () -> System.out.println("meta=" + a.getMetaData("Bindable", true)));
        call("as3class-method", () -> System.out.println("method=" + a.getMethod(new String[]{"probe"}, "method", true)));
        call("as3class-var", () -> System.out.println("var=" + a.getVariable(new String[]{"probe"}, "field", true)));
        call("as3class-accessors", () -> {
            System.out.println("getter=" + a.getGetter(new String[]{"probe"}, "prop", true));
            System.out.println("setter=" + a.getSetter(new String[]{"probe"}, "prop", true));
        });
        call("as3class-hierarchy", () -> {
            System.out.println("iface=" + a.implementsInterface("flash.events.IEventDispatcher"));
            System.out.println("sub=" + a.isSubclassOf("flash.display.Sprite"));
            System.out.println("assign=" + a.isAssignableTo("flash.display.Sprite"));
        });
        call("as3class-iterators", () -> System.out.println("vars=" + a.getVarIterator().hasNext()
                + " methods=" + a.getMethodIterator().hasNext()));
        call("as3class-ns", () -> invoke(a, As3Class.class, "convertNamespaces",
                new Class<?>[]{String[].class}, (Object) new String[]{"probe", "public", "internal"}));
        call("inheritance-class", () -> {
            InheritanceEvaluator e = new InheritanceEvaluator();
            System.out.println("value=" + e.evaluate(cx, cls));
            System.out.println("inh=" + e.getInheritance());
        });
        call("inheritance-tostring", () -> invoke(null, InheritanceEvaluator.class, "toString",
                new Class<?>[]{IdentifierNode.class}, (Object) null));
        call("typeanalyzer-meta", () -> System.out.println("md=" + ta.evaluate(cx, meta)));
        call("typeanalyzer-class", () -> {
            Object info = ta.analyzeClass(cx, new flex2.compiler.util.MultiName(
                    new String[]{"probe"}, "DeepProbe"));
            System.out.println("info=" + info);
            System.out.println("get=" + ta.getClassInfo("probe.DeepProbe"));
        });
        call("typeanalyzer-getnode", () -> System.out.println("node=" + invoke(ta, TypeAnalyzer.class,
                "getNode", new Class<?>[]{CompilationUnit.class}, unit)));
        call("hostcomponent-extension", () -> {
            ArgumentListNode hcArgs = new ArgumentListNode(null, 0);
            hcArgs.items.add(new LiteralStringNode("spark.components.Button"));
            MetaDataNode hm = new MetaDataNode(new LiteralArrayNode(hcArgs));
            hm.setId("HostComponent");
            hm.def = cls;
            unit.hostComponentMetaData = hm;
            unit.hostComponentOwnerClass = "probe.DeepProbe";
            flex2.compiler.as3.HostComponentExtension ext = new flex2.compiler.as3.HostComponentExtension(false);
            ext.parse1(unit, tt);
            ext.parse2(unit, tt);
            ext.generate(unit, tt);
            System.out.println("hostmeta=" + (hostMeta == null ? "null" : hostMeta.getId()));
        });
        call("managed2-full", () -> {
            Map<String, ManagedClassInfo> map = new HashMap<>();
            map.put("probe.DeepProbe", new ManagedClassInfo(cx, st, "probe.DeepProbe"));
            ManagedSecondPassEvaluator e = new ManagedSecondPassEvaluator(unit, map, ta, "", false, false);
            System.out.println("eval=" + e.evaluate(cx, cls));
            System.out.println("vars=" + invoke(e, ManagedSecondPassEvaluator.class,
                    "getTemplateVars", new Class<?>[0]));
            System.out.println("name=" + invoke(e, ManagedSecondPassEvaluator.class,
                    "getTemplateName", new Class<?>[0]));
            System.out.println("path=" + invoke(e, ManagedSecondPassEvaluator.class,
                    "getTemplatePath", new Class<?>[0]));
            System.out.println("suffix=" + invoke(e, ManagedSecondPassEvaluator.class,
                    "getGeneratedSuffix", new Class<?>[0]));
        });
    }
}
