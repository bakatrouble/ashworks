import flex2.compiler.util.CompilerControl;
import flex2.compiler.util.DualModeLineNumberMap;
import flex2.compiler.util.LineNumberMap;
import flex2.compiler.util.LinkedQNameMap;
import flex2.compiler.util.MimeMappings;
import flex2.compiler.util.MultiNameMap;
import flex2.compiler.util.NameMappings;
import flex2.compiler.util.PrefixMapping;
import flex2.compiler.util.QName;
import flex2.compiler.util.QNameSet;
import flex2.compiler.util.MultiName;
import flex2.compiler.util.graph.Algorithms;
import flex2.compiler.util.graph.DependencyGraph;
import flex2.compiler.util.graph.Edge;
import flex2.compiler.util.graph.Graph;
import flex2.compiler.util.graph.Vertex;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Collection;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.Stack;

/** Direct driver for residual util collection / graph / map getters. */
public class CollectionsProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) {
            Throwable c = t;
            while (c.getCause() != null) c = c.getCause();
            System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + c);
        }
    }

    public static void main(String[] args) throws Exception {
        final QName q1 = new QName("ns1", "A");
        final QName q2 = new QName("ns2", "B");

        call("QNameSet", () -> {
            QNameSet s = new QNameSet(4);
            s.add(q1); s.add("ns2", "B");
            System.out.println(s.toString() + " first=" + s.first() + " strings=" + s.getStringSet());
            QNameSet c = new QNameSet(new HashSet<QName>(java.util.Arrays.asList(q1, q2)));
            System.out.println("copy " + c.contains("ns1", "A"));
        });

        call("MultiNameMap", () -> {
            MultiNameMap m = new MultiNameMap(4);
            m.put(new MultiName("ns1:A"), q1);
            m.put(new MultiName("ns2:B"), q2);
            System.out.println("get=" + m.get(new MultiName("ns1:A")));
            Set<Map.Entry<MultiName, QName>> es = m.entrySet();
            Collection<QName> vs = m.values();
            System.out.println("entries=" + es.size() + " values=" + vs.size() + " " + m.toString());
            System.out.println("contains=" + m.containsKey(new String[]{"ns1"}, "A"));
            m.keySet(); m.size(); m.putAll(new MultiNameMap()); m.clear();
        });

        call("LinkedQNameMap", () -> {
            LinkedQNameMap<String> m = new LinkedQNameMap<String>(4);
            LinkedQNameMap<String> d = new LinkedQNameMap<String>();
            d.put("ns1", "A", "d");
            m.put("ns1", "A", "v");
            System.out.println("has=" + m.containsKey("ns1", "A") + "/" + m.containsKey("ns9", "Z")
                + "/" + d.containsKey("ns1", "A") + " get=" + m.get("ns1", "A"));
        });

        call("NameMappings", () -> {
            NameMappings m = new NameMappings();
            m.addClass("ns1", "A", "p.A");
            m.addLookupOnly("ns1", "B");
            System.out.println("lookupOnly=" + m.isLookupOnly("ns1", "B") + " ns=" + m.getNamespace("ns1"));
            m.getNamespaces(); m.copy(); m.addMappings(m);
            System.out.println("resolve=" + m.resolveClassName("ns1", "A"));
        });

        call("MimeMappings", () -> {
            MimeMappings mm = new MimeMappings();
            System.out.println("ext=" + mm.findExtension(MimeMappings.MXML));
            System.out.println("ext-unknown=" + mm.findExtension("application/x-none"));
            System.out.println("getMimeType=" + MimeMappings.getMimeType("f.mxml"));
            System.out.println("getExtension=" + MimeMappings.getExtension("text/mxml"));
            mm.set("text/x", "x"); mm.add("text/y", "y"); mm.remove("text/y");
        });

        call("graph-cycles", () -> {
            Graph<String, String> g = new Graph<String, String>();
            new Algorithms();
            Vertex<String, String> v1 = new Vertex<String, String>("a");
            Vertex<String, String> v2 = new Vertex<String, String>("b");
            g.addVertex(v1); g.addVertex(v2);
            g.addEdge(new Edge<String, String>(v2, v1, "w"));
            System.out.println("root=" + g.getRoot());
        });
        call("graph-detect", () -> {
            Graph<String, String> g = new Graph<String, String>();
            Vertex<String, String> v1 = new Vertex<String, String>("a");
            Vertex<String, String> v2 = new Vertex<String, String>("b");
            g.addVertex(v1); g.addVertex(v2);
            g.addEdge(new Edge<String, String>(v2, v1, "w"));
            System.out.println("cycles=" + Algorithms.detectCycles(g).size());
            System.out.println("cyclic=" + g.getVertices().size());
        });
        call("graph-equals", () -> {
            Vertex<String, String> v1 = new Vertex<String, String>("a");
            Vertex<String, String> v2 = new Vertex<String, String>("b");
            System.out.println("equals=" + v1.equals(v1) + "/" + v1.equals(v2) + "/" + v1.equals("x") +
                " edge-eq=" + new Edge<String, String>(v2, v1, "w").equals(new Edge<String, String>(v2, v1, "w")) +
                "/" + new Edge<String, String>(v2, v1, "w").equals(new Edge<String, String>(v1, v2, "w")) +
                "/" + v1.equals(new Edge<String, String>(v2, v1, "w")));
        });
        call("graph-dependency", () -> {
            DependencyGraph<String> dg = new DependencyGraph<String>();
            dg.put("k", "v"); dg.addDependency("a", "b");
            System.out.println("size=" + dg.size() + " keys=" + dg.keySet() + " has=" + dg.containsKey("k"));
            System.out.println("dep=" + dg.dependencyExists("a", "b") + " dep-miss=" + dg.dependencyExists("x", "y"));
        });

        call("CompilerControl", () -> {
            CompilerControl cc = new CompilerControl();
            cc.run(); cc.pause(); cc.stop();
            System.out.println("status=" + cc.getStatus());
        });

        call("SwcDependencyInfoImpl", () -> {
            Class<?> cls = Class.forName("flex2.compiler.util.SwcDependencyInfoImpl");
            Constructor<?> ctor = cls.getDeclaredConstructor();
            ctor.setAccessible(true);
            Object impl = ctor.newInstance();
            Field f = cls.getDeclaredField("dependencies");
            f.setAccessible(true);
            Object dg = f.get(impl);
            Class<?> dgCls = dg.getClass();
            Class<?> vCls = Class.forName("flex2.compiler.util.graph.Vertex");
            Constructor<?> vc = vCls.getDeclaredConstructor(Object.class);
            vc.setAccessible(true);
            Object v = vc.newInstance("a.swc");
            dgCls.getMethod("addVertex", vCls).invoke(dg, v);
            Method order = cls.getMethod("getSwcDependencyOrder");
            order.setAccessible(true);
            System.out.println("order=" + order.invoke(impl));
        });

        call("PrefixMapping", () -> {
            Stack<PrefixMapping> stack = new Stack<PrefixMapping>();
            PrefixMapping pm = new PrefixMapping("urn:test");
            stack.push(pm);
            System.out.println("uri=" + pm.getUri() + " ns=" + pm.getNs() + " hash=" + pm.hashCode());
            System.out.println("id=" + PrefixMapping.getNamespaceId("urn:test", stack));
            System.out.println("id-new=" + PrefixMapping.getNamespaceId("urn:other", stack));
            PrefixMapping.popNodeNamespace(stack);
        });

        call("LineNumberMap", () -> {
            LineNumberMap m = new LineNumberMap("old", "new");
            m.put(1, 10, 5);
            System.out.println("old=" + m.getOldName() + " get=" + m.get(12) + " miss=" + m.get(99));
            LineNumberMap one = new LineNumberMap("only");
            System.out.println("one=" + one.getOldName());
            Class<?> range = Class.forName("flex2.compiler.util.LineNumberMap$Range");
            Constructor<?> rc = range.getDeclaredConstructor(LineNumberMap.class, int.class, int.class);
            rc.setAccessible(true);
            Object r1 = rc.newInstance(m, 10, 5), r2 = rc.newInstance(m, 10, 5);
            Method cmp = range.getDeclaredMethod("compareTo", Object.class);
            cmp.setAccessible(true);
            System.out.println("cmp=" + cmp.invoke(r1, r2) + " range=" + r1);
            DualModeLineNumberMap dm = new DualModeLineNumberMap("o", "n");
            dm.put(1, 10, 5, true);
            System.out.println("temp=" + dm.get(12));
            dm.flushTemp();
            dm.put(1, 10, 5, false);
            System.out.println("perm=" + dm.get(12));
        });
    }
}
