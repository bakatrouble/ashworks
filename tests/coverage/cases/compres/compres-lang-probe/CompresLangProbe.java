import flex2.compiler.SymbolTable;
import flex2.compiler.common.CompilerConfiguration;
import flex2.compiler.common.Configuration;
import flex2.compiler.mxml.dom.DocumentNode;
import flex2.compiler.mxml.dom.Node;
import flex2.compiler.mxml.lang.NodeTypeResolver;
import flex2.compiler.mxml.lang.StandardDefs;
import flex2.compiler.mxml.lang.TypeCompatibility;
import flex2.compiler.mxml.rep.DocumentInfo;
import flex2.compiler.mxml.rep.MxmlDocument;
import flex2.compiler.mxml.reflect.Type;
import flex2.compiler.mxml.reflect.TypeTable;
import flex2.compiler.util.NameMappings;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;

public class CompresLangProbe {

    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    static Type proxy(TypeTable tt, String name, boolean assignable) {
        return (Type) Proxy.newProxyInstance(Type.class.getClassLoader(), new Class<?>[]{Type.class},
            (InvocationHandler) (p, m, a) -> {
                switch (m.getName()) {
                    case "getName": return name;
                    case "getTypeTable": return tt;
                    case "isAssignableTo": return assignable;
                    case "equals": return p == a[0] || (a[0] instanceof Type && name.equals(((Type) a[0]).getName()));
                    case "hashCode": return name.hashCode();
                    case "toString": return name;
                    default: return null;
                }
            });
    }
    static flex2.compiler.CompilationUnit unit(StandardDefs defs) throws Exception {
        flex2.compiler.Source source = new flex2.compiler.Source(
            new flex2.compiler.io.LocalFile(new java.io.File("Compres.mxml")),
            "", "Compres", null, false, true);
        flex2.compiler.CompilationUnit unit = source.newCompilationUnit(null,
            new flex2.compiler.CompilerContext());
        unit.setStandardDefs(defs);
        return unit;
    }
    static void setFinal(Object target, String name, Object value) throws Exception {
        java.lang.reflect.Field f = TypeTable.class.getDeclaredField(name);
        f.setAccessible(true);
        f.set(target, value);
    }
    static class StubTable extends TypeTable {
        StubTable() { super(new SymbolTable(new Configuration()), new NameMappings(),
                            StandardDefs.getStandardDefs("4.0"), null); }
        @Override public Type getType(String className) { return proxy(this, className, true); }
    }
    public static void main(String[] args) throws Exception {
        final StandardDefs defs = StandardDefs.getStandardDefs("4.0");
        final StubTable tt = new StubTable();
        setFinal(tt, "arrayType", proxy(tt, "Array", true));
        setFinal(tt, "objectType", proxy(tt, "Object", true));
        setFinal(tt, "stringType", proxy(tt, "String", true));
        setFinal(tt, "classType", proxy(tt, "Class", true));
        setFinal(tt, "vectorType", proxy(tt, SymbolTable.VECTOR + ".<String>", true));
        call("node-unknown", () -> {
            NodeTypeResolver r = new NodeTypeResolver(tt);
            r.invoke(null, new Node("uri", "weird"), null);
            System.out.println("unknown=" + r.resolveType(new Node("uri", "weird"), null));
        });
        call("node-local-class", () -> {
            NodeTypeResolver r = new NodeTypeResolver(tt);
            DocumentInfo info = new DocumentInfo("Compres.mxml", defs);
            DocumentNode root = new DocumentNode("", "");
            info.setRootNode(root, 0);
            root.addLocalClass("uri", "LocalThing", "LocalThing");
            flex2.compiler.CompilationUnit unit = unit(defs);
            MxmlDocument doc = new MxmlDocument(unit, tt, info,
                new CompilerConfiguration(new Configuration()));
            System.out.println("type=" + r.resolveType(new Node("uri", "LocalThing"), doc));
        });
        call("type-compat", () -> {
            Type vector = tt.vectorType;
            Type array = tt.arrayType;
            Type string = tt.stringType;
            System.out.println("vector-ok=" + TypeCompatibility.check(vector, string, vector, true, defs));
            System.out.println("vector-coerce=" + TypeCompatibility.check(vector, string, string, true, defs));
            System.out.println("vector-multi=" + TypeCompatibility.check(vector, string, string, false, defs));
            System.out.println("array-super=" + TypeCompatibility.check(tt.objectType,
                tt.objectType, array, false, defs));
            System.out.println("array-single=" + TypeCompatibility.check(array, string, string, true, defs));
            System.out.println("array-multi=" + TypeCompatibility.check(array, string, array, false, defs));
        });
        call("standard-defs-2006", () -> {
            Object old = StandardDefs.getStandardDefs("3.0");
            Class<?> c = old.getClass();
            System.out.println("fontface=" + c.getMethod("getFontFaceRulesTemplate").invoke(old));
            System.out.println("managed=" + c.getMethod("getManagedPropertyTemplate").invoke(old));
            System.out.println("stylelib=" + c.getMethod("getStyleLibraryTemplate").invoke(old));
            System.out.println("watcher=" + c.getMethod("getWatcherSetupUtilTemplate").invoke(old));
        });
    }
}
